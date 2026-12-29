//! Yohaku v2 wire contract; no transport or credentials in this crate.
//! Only sanitized data crosses the boundary.
use chrono::{DateTime, SecondsFormat, Utc};
use semver::Version;
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;
use winddesk_plugin_api::PublicSnapshot;

pub const SCHEMA: &str = "yohaku.companion.presence";
pub const SCHEMA_VERSION: u32 = 2;
/// Compatibility header value required by the inspected Companion protocol.
/// Independent product version is declared in Cargo metadata and User-Agent.
pub const COMPATIBILITY_VERSION: &str = "1.7.3";
const MAX_SAFE: u64 = 9_007_199_254_740_991;
const MAX_PAYLOAD: usize = 32 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ContractError {
    Unavailable,
    InvalidLimits,
    ClientVersion,
    InvalidSequence,
    InvalidLease,
    PayloadTooLarge,
    MissingMediaSession,
    InvalidResponse,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct CapabilitiesEnvelope {
    meta: ResponseMeta,
    data: Capabilities,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ResponseMeta {
    schema: String,
    schema_version: u32,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Capabilities {
    minimum_client_version: String,
    presence_schema_versions: Vec<u32>,
    features: Features,
    limits: Limits,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Features {
    live_desk: bool,
    media_timeline: bool,
    media_artwork: bool,
    #[serde(default)]
    media_playback_links: bool,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Limits {
    presence_payload_bytes: usize,
    presence_requests_per_minute: u32,
    presence_lease_min_seconds: u32,
    presence_lease_max_seconds: u32,
    recommended_heartbeat_seconds: u32,
    maximum_clock_skew_seconds: u32,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Negotiated {
    pub media_timeline: bool,
    pub media_artwork: bool,
    pub media_playback_links: bool,
    pub max_bytes: usize,
    pub requests_per_minute: u32,
    pub lease_min: u32,
    pub lease_max: u32,
    pub heartbeat_seconds: u32,
    pub max_clock_skew_seconds: u32,
}

pub fn negotiate(response: &[u8]) -> Result<Negotiated, ContractError> {
    // Read-only capability response is bounded independently of the server payload limit.
    if response.len() > 64 * 1024 {
        return Err(ContractError::InvalidResponse);
    }
    let envelope: CapabilitiesEnvelope =
        serde_json::from_slice(response).map_err(|_| ContractError::InvalidResponse)?;
    let data = envelope.data;
    if envelope.meta.schema != SCHEMA
        || envelope.meta.schema_version != SCHEMA_VERSION
        || !data.presence_schema_versions.contains(&SCHEMA_VERSION)
        || !data.features.live_desk
    {
        return Err(ContractError::Unavailable);
    }
    let minimum =
        Version::parse(&data.minimum_client_version).map_err(|_| ContractError::InvalidResponse)?;
    let supported = Version::parse(COMPATIBILITY_VERSION).expect("fixed compatibility version");
    if minimum > supported {
        return Err(ContractError::ClientVersion);
    }
    let l = data.limits;
    let lease_min = l.presence_lease_min_seconds.max(30);
    let lease_max = l.presence_lease_max_seconds.min(120);
    if l.presence_payload_bytes == 0
        || l.presence_requests_per_minute == 0
        || lease_min > lease_max
        || l.recommended_heartbeat_seconds == 0
        || l.recommended_heartbeat_seconds >= lease_max
        || 60_u32.div_ceil(l.recommended_heartbeat_seconds)
            >= l.presence_requests_per_minute.min(30)
    {
        return Err(ContractError::InvalidLimits);
    }
    Ok(Negotiated {
        media_timeline: data.features.media_timeline,
        media_artwork: data.features.media_artwork,
        media_playback_links: data.features.media_playback_links,
        max_bytes: l.presence_payload_bytes.min(MAX_PAYLOAD),
        requests_per_minute: l.presence_requests_per_minute.min(30),
        lease_min,
        lease_max,
        heartbeat_seconds: l.recommended_heartbeat_seconds,
        max_clock_skew_seconds: l.maximum_clock_skew_seconds.min(30),
    })
}

#[derive(Clone, Debug)]
pub struct RequestContext {
    pub request_id: Uuid,
    pub device_id: Uuid,
    pub sequence: u64,
    pub observed_at: DateTime<Utc>,
}
fn timestamp(time: DateTime<Utc>) -> String {
    time.to_rfc3339_opts(SecondsFormat::Millis, true)
}
fn meta(context: &RequestContext) -> Result<Value, ContractError> {
    if context.sequence > MAX_SAFE {
        return Err(ContractError::InvalidSequence);
    }
    Ok(
        json!({"schema":SCHEMA,"schemaVersion":SCHEMA_VERSION,"requestId":context.request_id.to_string(),"deviceId":context.device_id.to_string(),"sequence":context.sequence,"observedAt":timestamp(context.observed_at)}),
    )
}
fn bounded(value: Value, negotiated: &Negotiated) -> Result<Vec<u8>, ContractError> {
    let bytes = serde_json::to_vec(&value).map_err(|_| ContractError::InvalidResponse)?;
    if bytes.len() > negotiated.max_bytes {
        return Err(ContractError::PayloadTooLarge);
    }
    Ok(bytes)
}
/// The caller must retain this exact encoded body for an ambiguous retry.
pub fn encode_presence(
    context: &RequestContext,
    negotiated: &Negotiated,
    ttl_seconds: u32,
    snapshot: &PublicSnapshot,
    session_id: Option<Uuid>,
) -> Result<Vec<u8>, ContractError> {
    if ttl_seconds < negotiated.lease_min
        || ttl_seconds > negotiated.lease_max
        || ttl_seconds <= negotiated.heartbeat_seconds
    {
        return Err(ContractError::InvalidLease);
    }
    let media = if negotiated.media_timeline {
        match snapshot.media() {
            Some(m) => {
                let id = session_id.ok_or(ContractError::MissingMediaSession)?;
                Some(
                    json!({"sessionId":id.to_string(),"kind":m.kind().as_str(),"title":m.title(),"artist":m.artist(),"album":m.album(),"player":null,"playback":{"state":if m.playing(){"playing"}else{"paused"},"durationMs":m.duration_ms(),"positionMs":m.position_ms(),"sampledAt":timestamp(context.observed_at),"rate":m.rate()},"artwork":null,"link":null}),
                )
            }
            None => None,
        }
    } else {
        None
    };
    bounded(
        json!({"meta":meta(context)?,"data":{"availability":if media.is_some(){"active"}else{"idle"},"lease":{"ttlSeconds":ttl_seconds},"application":null,"media":media}}),
        negotiated,
    )
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClearReason {
    Paused,
    Sleep,
    Shutdown,
    PrivacyChanged,
    ConnectionRemoved,
}
impl ClearReason {
    fn as_str(self) -> &'static str {
        match self {
            Self::Paused => "paused",
            Self::Sleep => "sleep",
            Self::Shutdown => "shutdown",
            Self::PrivacyChanged => "privacyChanged",
            Self::ConnectionRemoved => "connectionRemoved",
        }
    }
}
pub fn encode_clear(
    context: &RequestContext,
    negotiated: &Negotiated,
    reason: ClearReason,
) -> Result<Vec<u8>, ContractError> {
    bounded(
        json!({"meta":meta(context)?,"data":{"reason":reason.as_str()}}),
        negotiated,
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use winddesk_plugin_api::{sanitize_media, Consent, MediaObservation};
    fn caps() -> Value {
        json!({"meta":{"schema":SCHEMA,"schemaVersion":2},"data":{"minimumClientVersion":"1.7.3","presenceSchemaVersions":[2],"features":{"liveDesk":true,"mediaTimeline":true,"mediaArtwork":true},"limits":{"presencePayloadBytes":32768,"presenceRequestsPerMinute":30,"presenceLeaseMinSeconds":30,"presenceLeaseMaxSeconds":120,"recommendedHeartbeatSeconds":30,"maximumClockSkewSeconds":30}}})
    }
    fn parse(value: Value) -> Result<Negotiated, ContractError> {
        negotiate(&serde_json::to_vec(&value).unwrap())
    }
    fn ctx() -> RequestContext {
        RequestContext {
            request_id: Uuid::new_v4(),
            device_id: Uuid::new_v4(),
            sequence: 1,
            observed_at: Utc::now(),
        }
    }
    fn snap(playing: bool, consent: bool) -> PublicSnapshot {
        sanitize_media(
            Some(MediaObservation {
                title: Some("Synthetic fixture".into()),
                playing: Some(playing),
                position_ms: Some(0),
                ..Default::default()
            }),
            Consent { media: consent },
        )
    }
    #[test]
    fn rejects_unsupported_server() {
        let mut v = caps();
        v["data"]["minimumClientVersion"] = json!("1.8.0");
        assert_eq!(parse(v), Err(ContractError::ClientVersion));
    }
    #[test]
    fn rejects_schema_without_live_desk() {
        let mut v = caps();
        v["data"]["features"]["liveDesk"] = json!(false);
        assert_eq!(parse(v), Err(ContractError::Unavailable));
    }
    #[test]
    fn rejects_invalid_limits() {
        let mut v = caps();
        v["data"]["limits"]["presenceLeaseMaxSeconds"] = json!(20);
        assert_eq!(parse(v), Err(ContractError::InvalidLimits));
    }
    #[test]
    fn valid_active_exact_nullable_fields() {
        let n = parse(caps()).unwrap();
        let c = ctx();
        let id = Uuid::new_v4();
        let bytes = encode_presence(&c, &n, 60, &snap(true, true), Some(id)).unwrap();
        let v: Value = serde_json::from_slice(&bytes).unwrap();
        let d = &v["data"];
        assert_eq!(d["availability"], "active");
        assert_eq!(d["application"], Value::Null);
        assert_eq!(d["media"]["sessionId"], id.to_string());
        assert_eq!(d["media"]["playback"]["durationMs"], Value::Null);
        assert_eq!(d["media"]["playback"]["positionMs"], 0);
        assert_eq!(d["media"]["artwork"], Value::Null);
        assert_eq!(d["media"]["link"], Value::Null);
        assert_eq!(v["meta"]["sequence"], 1);
        assert_eq!(
            bytes,
            encode_presence(&c, &n, 60, &snap(true, true), Some(id)).unwrap()
        );
    }
    #[test]
    fn opt_out_and_missing_capability_are_idle() {
        let n = parse(caps()).unwrap();
        let v: Value = serde_json::from_slice(
            &encode_presence(&ctx(), &n, 60, &snap(true, false), None).unwrap(),
        )
        .unwrap();
        assert_eq!(v["data"]["availability"], "idle");
        assert_eq!(v["data"]["media"], Value::Null);
        let mut ca = caps();
        ca["data"]["features"]["mediaTimeline"] = json!(false);
        let n = parse(ca).unwrap();
        let v: Value = serde_json::from_slice(
            &encode_presence(&ctx(), &n, 60, &snap(true, true), None).unwrap(),
        )
        .unwrap();
        assert_eq!(v["data"]["media"], Value::Null);
    }
    #[test]
    fn paused_media_zero_rate() {
        let n = parse(caps()).unwrap();
        let v: Value = serde_json::from_slice(
            &encode_presence(&ctx(), &n, 60, &snap(false, true), Some(Uuid::new_v4())).unwrap(),
        )
        .unwrap();
        assert_eq!(v["data"]["media"]["playback"]["state"], "paused");
        assert_eq!(v["data"]["media"]["playback"]["rate"], 0.0);
    }
    #[test]
    fn invalid_sequence_lease_and_session_rejected() {
        let n = parse(caps()).unwrap();
        let mut c = ctx();
        c.sequence = MAX_SAFE + 1;
        assert_eq!(
            encode_clear(&c, &n, ClearReason::Sleep),
            Err(ContractError::InvalidSequence)
        );
        let c = ctx();
        assert_eq!(
            encode_presence(&c, &n, 10, &snap(true, false), None),
            Err(ContractError::InvalidLease)
        );
        assert_eq!(
            encode_presence(&c, &n, 60, &snap(true, true), None),
            Err(ContractError::MissingMediaSession)
        );
    }
    #[test]
    fn clear_reasons_and_payload_bound() {
        let mut n = parse(caps()).unwrap();
        let c = ctx();
        let v: Value =
            serde_json::from_slice(&encode_clear(&c, &n, ClearReason::PrivacyChanged).unwrap())
                .unwrap();
        assert_eq!(v["data"]["reason"], "privacyChanged");
        n.max_bytes = 5;
        assert_eq!(
            encode_clear(&c, &n, ClearReason::Shutdown),
            Err(ContractError::PayloadTooLarge)
        );
    }
}
pub mod transport;

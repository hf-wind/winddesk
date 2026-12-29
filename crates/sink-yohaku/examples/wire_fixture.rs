// Synthetic fixtures only, no credentials or HTTP calls.
use chrono::Utc;
use serde_json::{json, Value};
use uuid::Uuid;
use winddesk_plugin_api::{sanitize_media, Consent, MediaObservation};
use winddesk_sink_yohaku::{encode_clear, encode_presence, negotiate, ClearReason, RequestContext};
fn main() {
    let caps = json!({"meta":{"schema":"yohaku.companion.presence","schemaVersion":2},"data":{"minimumClientVersion":"1.7.3","presenceSchemaVersions":[2],"features":{"liveDesk":true,"mediaTimeline":true,"mediaArtwork":true},"limits":{"presencePayloadBytes":32768,"presenceRequestsPerMinute":30,"presenceLeaseMinSeconds":30,"presenceLeaseMaxSeconds":120,"recommendedHeartbeatSeconds":30,"maximumClockSkewSeconds":30}}});
    let n = negotiate(&serde_json::to_vec(&caps).unwrap()).unwrap();
    let c = RequestContext {
        request_id: Uuid::new_v4(),
        device_id: Uuid::new_v4(),
        sequence: 1,
        observed_at: Utc::now(),
    };
    let snap = sanitize_media(
        Some(MediaObservation {
            title: Some("Synthetic fixture".into()),
            playing: Some(true),
            position_ms: Some(0),
            ..Default::default()
        }),
        Consent { media: true },
    );
    let as_json = |bytes: Vec<u8>| serde_json::from_slice::<Value>(&bytes).unwrap();
    let active = as_json(encode_presence(&c, &n, 60, &snap, Some(Uuid::new_v4())).unwrap());
    let idle = as_json(encode_presence(&c, &n, 60, &Default::default(), None).unwrap());
    let clear = as_json(encode_clear(&c, &n, ClearReason::PrivacyChanged).unwrap());
    println!("{}", json!({"active":active,"idle":idle,"clear":clear}));
}

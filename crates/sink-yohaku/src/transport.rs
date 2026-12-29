use crate::{negotiate, Negotiated, RequestContext, COMPATIBILITY_VERSION, SCHEMA, SCHEMA_VERSION};
use reqwest::blocking::{Client, RequestBuilder, Response};
use reqwest::header::{ACCEPT, CONTENT_TYPE};
use reqwest::redirect::Policy;
use reqwest::Method;
use serde::{Deserialize, Serialize};
use serde_json::json;
use std::io::Read;
use std::time::Duration;
use url::{Host, Url};
use uuid::Uuid;
use zeroize::Zeroize;
const MAX_RESPONSE: usize = 64 * 1024;
const MAX_SAFE: u64 = 9_007_199_254_740_991;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ApiError {
    InvalidUrl,
    InvalidPairing,
    Unavailable,
    InvalidResponse,
    Network,
    Timeout,
    Revoked,
    ScopeDenied,
    PairExpired,
    RateLimited(u64),
    SequenceRejected(u64),
    Rejected(u16),
}
impl ApiError {
    pub fn user_message(&self) -> &'static str {
        match self {
            Self::InvalidUrl => "API 地址无效；除本机环回地址外必须使用 HTTPS。",
            Self::InvalidPairing => "配对码或设备名称不符合要求。",
            Self::Unavailable => "服务器不支持当前 Companion v2 客户端能力。",
            Self::InvalidResponse => "服务器响应无法验证，请检查 API 地址和版本。",
            Self::Network => "无法连接服务器，请检查网络。",
            Self::Timeout => "请求超时，请检查网络或稍后重试。",
            Self::Revoked => "设备令牌已失效，请重新配对。",
            Self::ScopeDenied => "设备没有实时状态写入权限。",
            Self::PairExpired => "配对码已过期或已使用，请重新生成。",
            Self::RateLimited(_) => "服务器限制请求频率，将稍后重试。",
            Self::SequenceRejected(_) => "服务器序号发生冲突，已停止共享以保护状态。",
            Self::Rejected(_) => "服务器拒绝请求，请核实配置。",
        }
    }
}
impl std::fmt::Display for ApiError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.user_message())
    }
}
impl std::error::Error for ApiError {}

#[derive(Clone)]
pub struct ApiClient {
    base: Url,
    client: Client,
}
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PairRecord {
    pub api_url: String,
    pub device_name: String,
    pub device_id: Uuid,
    pub device_token: String,
    pub next_sequence: u64,
}
impl Drop for PairRecord {
    fn drop(&mut self) {
        self.device_token.zeroize();
    }
}
impl PairRecord {
    pub fn valid(&self) -> bool {
        parse_base(&self.api_url).is_ok()
            && valid_token(self.device_id, &self.device_token)
            && self.next_sequence <= MAX_SAFE
            && !self.device_name.trim().is_empty()
    }
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Claim {
    device_id: Uuid,
    device_token: String,
    scopes: Vec<String>,
    next_sequence: u64,
}
#[derive(Deserialize)]
struct Data<T> {
    data: T,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Mutation {
    accepted_sequence: u64,
    state: PublicState,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PublicState {
    schema_version: u32,
    revision: u64,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct MutationMeta {
    schema: String,
    schema_version: u32,
    request_id: Uuid,
}
#[derive(Deserialize)]
struct Receipt {
    meta: MutationMeta,
    data: Mutation,
}
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Failure {
    code: Option<String>,
    accepted_sequence: Option<u64>,
    retry_after_ms: Option<u64>,
}
#[derive(Deserialize)]
struct ErrorBody {
    error: Failure,
}
fn loopback(u: &Url) -> bool {
    match u.host() {
        Some(Host::Domain("localhost")) => true,
        Some(Host::Ipv4(a)) => a.is_loopback(),
        Some(Host::Ipv6(a)) => a.is_loopback(),
        _ => false,
    }
}
pub fn parse_base(input: &str) -> Result<Url, ApiError> {
    let mut u = Url::parse(input.trim()).map_err(|_| ApiError::InvalidUrl)?;
    if !u.username().is_empty()
        || u.password().is_some()
        || u.query().is_some()
        || u.fragment().is_some()
        || u.host().is_none()
        || !(u.scheme() == "https" || (u.scheme() == "http" && loopback(&u)))
    {
        return Err(ApiError::InvalidUrl);
    }
    let path = format!("{}/", u.path().trim_end_matches('/'));
    u.set_path(&path);
    Ok(u)
}
fn valid_token(id: Uuid, t: &str) -> bool {
    let prefix = format!("yhc_{id}.");
    t.strip_prefix(&prefix).is_some_and(|s| {
        s.len() == 43
            && s.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
    })
}
fn network(e: reqwest::Error) -> ApiError {
    if e.is_timeout() {
        ApiError::Timeout
    } else {
        ApiError::Network
    }
}
fn safe_body(response: Response) -> Result<Vec<u8>, ApiError> {
    let mut bytes = Vec::new();
    response
        .take((MAX_RESPONSE + 1) as u64)
        .read_to_end(&mut bytes)
        .map_err(|_| ApiError::Network)?;
    if bytes.len() > MAX_RESPONSE {
        return Err(ApiError::InvalidResponse);
    }
    Ok(bytes)
}
fn classify(status: u16, body: &[u8]) -> ApiError {
    let parsed = serde_json::from_slice::<ErrorBody>(body).ok();
    let failure = parsed.as_ref().map(|p| &p.error);
    match failure.and_then(|f| f.code.as_deref()) {
        Some("COMPANION_DEVICE_REVOKED") => ApiError::Revoked,
        Some("COMPANION_SCOPE_DENIED") => ApiError::ScopeDenied,
        Some("COMPANION_PAIRING_EXPIRED") => ApiError::PairExpired,
        Some("COMPANION_SEQUENCE_STALE" | "COMPANION_SEQUENCE_CONFLICT") => failure
            .and_then(|f| f.accepted_sequence)
            .filter(|n| *n < MAX_SAFE)
            .map_or(ApiError::InvalidResponse, ApiError::SequenceRejected),
        _ => match status {
            401 => ApiError::Revoked,
            403 => ApiError::ScopeDenied,
            426 => ApiError::Unavailable,
            429 => ApiError::RateLimited(
                failure
                    .and_then(|f| f.retry_after_ms)
                    .unwrap_or(30_000)
                    .clamp(1_000, 120_000),
            ),
            _ => ApiError::Rejected(status),
        },
    }
}
impl ApiClient {
    pub fn new(input: &str) -> Result<Self, ApiError> {
        let base = parse_base(input)?;
        let mut b = Client::builder()
            .redirect(Policy::none())
            .timeout(Duration::from_secs(5))
            .connect_timeout(Duration::from_secs(3))
            .user_agent(concat!("WindDesk/", env!("CARGO_PKG_VERSION")));
        if loopback(&base) {
            b = b.no_proxy();
        }
        let client = b.build().map_err(network)?;
        Ok(Self { base, client })
    }
    pub fn base_url(&self) -> &str {
        self.base.as_str()
    }
    fn request(&self, method: Method, path: &str) -> Result<RequestBuilder, ApiError> {
        let url = self.base.join(path).map_err(|_| ApiError::InvalidUrl)?;
        if url.origin() != self.base.origin() {
            return Err(ApiError::InvalidUrl);
        }
        Ok(self
            .client
            .request(method, url)
            .header(ACCEPT, "application/json"))
    }
    fn execute(builder: RequestBuilder) -> Result<Vec<u8>, ApiError> {
        let response = builder.send().map_err(network)?;
        let status = response.status();
        let body = safe_body(response)?;
        if !status.is_success() {
            return Err(classify(status.as_u16(), &body));
        }
        Ok(body)
    }
    pub fn capabilities(&self) -> Result<Negotiated, ApiError> {
        let body = Self::execute(self.request(Method::GET, "companion/capabilities")?)?;
        negotiate(&body).map_err(|_| ApiError::Unavailable)
    }
    /// Claims a user-supplied one-use code. No implicit sharing.
    pub fn pair(&self, code: &str, device_name: &str) -> Result<PairRecord, ApiError> {
        use unicode_normalization::UnicodeNormalization;
        let name: String = device_name.trim().nfc().collect();
        if name.is_empty()
            || name.chars().count() > 120
            || name.chars().any(|c| c.is_control())
            || code.trim().is_empty()
            || code.len() > 32
            || !code.is_ascii()
        {
            return Err(ApiError::InvalidPairing);
        }
        self.capabilities()?;
        let mut body = Self::execute(
            self.request(Method::POST, "companion/pairings/claim")?
                .json(&json!({"pairingCode":code.trim(),"deviceName":name})),
        )?;
        let parsed = serde_json::from_slice::<Data<Claim>>(&body);
        body.zeroize();
        let mut claim = parsed.map_err(|_| ApiError::InvalidResponse)?.data;
        if !valid_token(claim.device_id, &claim.device_token)
            || !claim.scopes.iter().any(|s| s == "companion:presence:write")
            || claim.next_sequence >= MAX_SAFE
        {
            claim.device_token.zeroize();
            return Err(ApiError::InvalidResponse);
        }
        Ok(PairRecord {
            api_url: self.base_url().into(),
            device_name: name,
            device_id: claim.device_id,
            device_token: claim.device_token,
            next_sequence: claim.next_sequence,
        })
    }
    /// Presence mutation only. The caller serializes operations and persists sequence
    /// before this call. Exact retries reuse the same body and request context.
    pub fn mutate(
        &self,
        record: &PairRecord,
        context: &RequestContext,
        body: &[u8],
        clear: bool,
    ) -> Result<u64, ApiError> {
        if !record.valid()
            || record.device_id != context.device_id
            || record.api_url != self.base_url()
            || body.len() > 32 * 1024
        {
            return Err(ApiError::InvalidResponse);
        }
        let (method, path) = if clear {
            (Method::POST, "companion/presence/clear")
        } else {
            (Method::PUT, "companion/presence")
        };
        let bytes = Self::execute(
            self.request(method, path)?
                .bearer_auth(&record.device_token)
                .header(CONTENT_TYPE, "application/json")
                .header("X-Yohaku-Companion-Version", COMPATIBILITY_VERSION)
                .body(body.to_vec()),
        )?;
        let response: Receipt =
            serde_json::from_slice(&bytes).map_err(|_| ApiError::InvalidResponse)?;
        if response.meta.schema != SCHEMA
            || response.meta.schema_version != SCHEMA_VERSION
            || response.meta.request_id != context.request_id
            || response.data.accepted_sequence != context.sequence
            || response.data.state.schema_version != SCHEMA_VERSION
            || response.data.state.revision > MAX_SAFE
        {
            return Err(ApiError::InvalidResponse);
        }
        Ok(response.data.state.revision)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn urls_fail_closed() {
        for u in [
            "http://example.com",
            "https://user:pass@example.com",
            "https://example.com?token=x",
            "file:///tmp/a",
            "https://example.com#x",
        ] {
            assert!(parse_base(u).is_err(), "{u}");
        }
        assert_eq!(
            parse_base("http://127.0.0.1:2334/api/v3").unwrap().as_str(),
            "http://127.0.0.1:2334/api/v3/"
        );
    }
    #[test]
    fn token_must_match_device() {
        let id = Uuid::new_v4();
        let token = format!("yhc_{id}.{}", "a".repeat(43));
        assert!(valid_token(id, &token));
        assert!(!valid_token(Uuid::new_v4(), &token));
    }
    #[test]
    fn errors_do_not_echo_server_data() {
        let body=br#"{"error":{"code":"COMPANION_SEQUENCE_STALE","acceptedSequence":5,"message":"private"}} "#;
        assert_eq!(classify(409, body), ApiError::SequenceRejected(5));
        assert!(!classify(409, body).to_string().contains("private"));
        assert_eq!(classify(429, b""), ApiError::RateLimited(30000));
    }
}

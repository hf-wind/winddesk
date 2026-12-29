//! Local read-only probe; never claims a device or sends presence.
use winddesk_sink_yohaku::transport::ApiClient;
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let api = std::env::args().nth(1).ok_or("Provide the API base URL")?;
    let capability = ApiClient::new(&api)?.capabilities()?;
    println!("presence_v2=true media_timeline={} media_artwork={} heartbeat_seconds={} lease_min={} lease_max={}", capability.media_timeline, capability.media_artwork,capability.heartbeat_seconds,capability.lease_min,capability.lease_max);
    Ok(())
}

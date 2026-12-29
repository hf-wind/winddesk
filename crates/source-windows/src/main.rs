//! Local P0/P1 probe; never prints raw track text or device identifiers.
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use winddesk_plugin_api::Consent;
    use winddesk_source_windows::windows_source::MediaSource;
    let consent = Consent { media: true };
    let source = MediaSource::new(consent)?.expect("explicit local test consent");
    println!("windows_media_sessions={}", source.session_count()?);
    match source.capture_current(consent)? {
        Some(m) => println!("current_media=true title_present={} artist_present={} album_present={} position_available={} duration_available={}", m.title.is_some(), m.artist.is_some(), m.album.is_some(), m.position_ms.is_some(), m.duration_ms.is_some()),
        None => println!("current_media=false"),
    }
    Ok(())
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows is required for this probe");
    std::process::exit(2);
}

//! P0 probe. Only emits session count and field-presence booleans, never private values.
#[cfg(windows)]
fn probe() -> windows::core::Result<()> {
    use windows::Media::Control::GlobalSystemMediaTransportControlsSessionManager as Manager;
    let manager = Manager::RequestAsync()?.join()?;
    let sessions = manager.GetSessions()?;
    println!("windows_media_sessions={}", sessions.Size()?);
    for index in 0..sessions.Size()? {
        let session = sessions.GetAt(index)?;
        let properties = session.TryGetMediaPropertiesAsync()?.join()?;
        let timeline = session.GetTimelineProperties()?;
        let _playback = session.GetPlaybackInfo()?;
        println!("session={index} title_present={} artist_present={} album_present={} position_available={} duration_available={}", !properties.Title()?.is_empty(), !properties.Artist()?.is_empty(), !properties.AlbumTitle()?.is_empty(), timeline.Position()?.Duration >= 0, timeline.EndTime()?.Duration > timeline.StartTime()?.Duration);
    }
    Ok(())
}
#[cfg(windows)]
fn main() -> windows::core::Result<()> {
    use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};
    // This is the process main thread; a successful initialization is balanced.
    unsafe {
        RoInitialize(RO_INIT_MULTITHREADED)?;
    }
    let result = probe();
    unsafe {
        RoUninitialize();
    }
    result
}
#[cfg(not(windows))]
fn main() {
    eprintln!("Windows is required for this probe");
    std::process::exit(2);
}

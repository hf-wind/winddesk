//! Native SMTC source; callers must explicitly opt in before capture. Windows only.
use winddesk_plugin_api::Consent;
#[cfg(windows)]
pub mod windows_source {
    use super::Consent;
    use std::marker::PhantomData;
    use std::rc::Rc;
    use std::time::{Duration, SystemTime, UNIX_EPOCH};
    use winddesk_plugin_api::{MediaKind, MediaObservation};
    use windows::Media::Control::{
        GlobalSystemMediaTransportControlsSessionManager as Manager,
        GlobalSystemMediaTransportControlsSessionPlaybackStatus as Status,
    };
    use windows::Media::MediaPlaybackType;
    use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_MULTITHREADED};

    /// The WinRT apartment is thread-bound and balances successful initialization.
    pub struct MediaSource {
        manager: Manager,
        _apartment: Apartment,
    }
    struct Apartment(PhantomData<Rc<()>>);
    impl Apartment {
        fn init() -> windows::core::Result<Self> {
            unsafe {
                RoInitialize(RO_INIT_MULTITHREADED)?;
            }
            Ok(Self(PhantomData))
        }
    }
    impl Drop for Apartment {
        fn drop(&mut self) {
            unsafe {
                RoUninitialize();
            }
        }
    }
    fn ms(ticks: i64) -> Option<u64> {
        u64::try_from(ticks).ok().map(|v| v / 10_000)
    }
    fn filetime_to_system_time(ticks: i64) -> Option<SystemTime> {
        const EPOCH_OFFSET: i64 = 116_444_736_000_000_000;
        let unix = ticks.checked_sub(EPOCH_OFFSET)?;
        let unix = u64::try_from(unix).ok()?;
        UNIX_EPOCH.checked_add(Duration::from_nanos(unix.checked_mul(100)?))
    }
    fn position_now(
        position_ms: Option<u64>,
        duration_ms: Option<u64>,
        playing: bool,
        rate: Option<f64>,
        sample: Option<SystemTime>,
        now: SystemTime,
    ) -> Option<u64> {
        let p = position_ms?;
        let value = if playing {
            let rate = rate.filter(|v| v.is_finite() && *v > 0.0 && *v <= 4.0)?;
            let elapsed = now.duration_since(sample?).ok()?;
            // A stale sample is not evidence of continued playback.
            if elapsed > Duration::from_secs(30) {
                return None;
            }
            p.saturating_add((elapsed.as_secs_f64() * 1000.0 * rate) as u64)
        } else {
            p
        };
        Some(duration_ms.map_or(value, |d| value.min(d)))
    }
    impl MediaSource {
        pub fn new(consent: Consent) -> windows::core::Result<Option<Self>> {
            if !consent.media {
                return Ok(None);
            }
            let apartment = Apartment::init()?;
            let manager = Manager::RequestAsync()?.join()?;
            Ok(Some(Self {
                manager,
                _apartment: apartment,
            }))
        }
        pub fn session_count(&self) -> windows::core::Result<u32> {
            self.manager.GetSessions()?.Size()
        }
        pub fn capture_current(
            &self,
            consent: Consent,
        ) -> windows::core::Result<Option<MediaObservation>> {
            if !consent.media || self.session_count()? == 0 {
                return Ok(None);
            }
            let session = self.manager.GetCurrentSession()?;
            let info = session.GetPlaybackInfo()?;
            let state = info.PlaybackStatus()?;
            let playing = if state == Status::Playing {
                true
            } else if state == Status::Paused {
                false
            } else {
                return Ok(None);
            };
            let props = session.TryGetMediaPropertiesAsync()?.join()?;
            let rate = info
                .PlaybackRate()
                .ok()
                .and_then(|v| v.Value().ok())
                .filter(|v| v.is_finite() && *v > 0.0 && *v <= 4.0);
            let kind = match info.PlaybackType().ok().and_then(|v| v.Value().ok()) {
                Some(MediaPlaybackType::Music) => MediaKind::Music,
                Some(MediaPlaybackType::Video) => MediaKind::Video,
                _ => MediaKind::Unknown,
            };
            let (mut duration, mut position) = (None, None);
            if let Ok(timeline) = session.GetTimelineProperties() {
                if let (Ok(start), Ok(end), Ok(pos)) = (
                    timeline.StartTime(),
                    timeline.EndTime(),
                    timeline.Position(),
                ) {
                    duration = end
                        .Duration
                        .checked_sub(start.Duration)
                        .and_then(ms)
                        .filter(|d| *d > 0);
                    let observed = pos.Duration.checked_sub(start.Duration).and_then(ms);
                    let sample = timeline
                        .LastUpdatedTime()
                        .ok()
                        .and_then(|v| filetime_to_system_time(v.UniversalTime));
                    position =
                        position_now(observed, duration, playing, rate, sample, SystemTime::now());
                }
            }
            fn text(s: windows::core::HSTRING) -> Option<String> {
                if s.is_empty() {
                    None
                } else {
                    Some(s.to_string_lossy())
                }
            }
            Ok(Some(MediaObservation {
                title: text(props.Title()?),
                artist: text(props.Artist()?),
                album: text(props.AlbumTitle()?),
                playing: Some(playing),
                kind,
                playback_rate: rate,
                duration_ms: duration,
                position_ms: position,
            }))
        }
    }
    #[cfg(test)]
    mod tests {
        use super::*;
        #[test]
        fn disabled_source_does_not_initialize() {
            assert!(MediaSource::new(Consent::default()).unwrap().is_none());
        }
        #[test]
        fn position_preserves_zero_and_refuses_unknown_rate() {
            let now = UNIX_EPOCH + Duration::from_secs(100);
            assert_eq!(
                position_now(Some(0), Some(5000), false, None, None, now),
                Some(0)
            );
            assert_eq!(
                position_now(Some(0), Some(5000), true, None, Some(now), now),
                None
            );
        }
        #[test]
        fn position_extrapolates_only_fresh_source() {
            let now = UNIX_EPOCH + Duration::from_secs(100);
            assert_eq!(
                position_now(
                    Some(400),
                    Some(2000),
                    true,
                    Some(1.0),
                    Some(now - Duration::from_secs(1)),
                    now
                ),
                Some(1400)
            );
            assert_eq!(
                position_now(
                    Some(400),
                    Some(2000),
                    true,
                    Some(1.0),
                    Some(now - Duration::from_secs(31)),
                    now
                ),
                None
            );
        }
        #[test]
        fn converts_time_without_overflow() {
            assert_eq!(
                filetime_to_system_time(116_444_736_000_000_000),
                Some(UNIX_EPOCH)
            );
            assert!(filetime_to_system_time(i64::MIN).is_none());
            assert!(filetime_to_system_time(i64::MAX).is_none());
        }
    }
}

//! P0 typed privacy boundary. No network access from this crate.
//! Full protocol normalization and policy evaluation belong in the next gate.

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MediaObservation {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub playing: Option<bool>,
    pub duration_ms: Option<u64>,
    pub position_ms: Option<u64>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Consent {
    pub media: bool,
}

/// A deliberately separate type: destination adapters cannot read raw source objects.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PublicMedia {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
    playing: bool,
    duration_ms: Option<u64>,
    position_ms: Option<u64>,
}

impl PublicMedia {
    pub fn title(&self) -> Option<&str> {
        self.title.as_deref()
    }
    pub fn artist(&self) -> Option<&str> {
        self.artist.as_deref()
    }
    pub fn album(&self) -> Option<&str> {
        self.album.as_deref()
    }
    pub fn playing(&self) -> bool {
        self.playing
    }
    pub fn duration_ms(&self) -> Option<u64> {
        self.duration_ms
    }
    pub fn position_ms(&self) -> Option<u64> {
        self.position_ms
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PublicSnapshot {
    media: Option<PublicMedia>,
}

impl PublicSnapshot {
    pub fn media(&self) -> Option<&PublicMedia> {
        self.media.as_ref()
    }
}

const MAX_JS_SAFE_INTEGER: u64 = 9_007_199_254_740_991;
fn clean(value: Option<String>) -> Option<String> {
    value.and_then(|text| {
        let result: String = text
            .trim()
            .chars()
            .filter(|ch| !ch.is_control())
            .take(300)
            .collect();
        let result = result.trim().to_owned();
        if result.is_empty() {
            None
        } else {
            Some(result)
        }
    })
}
fn timing(value: Option<u64>) -> Option<u64> {
    value.filter(|n| *n <= MAX_JS_SAFE_INTEGER)
}

pub fn sanitize_media(observation: Option<MediaObservation>, consent: Consent) -> PublicSnapshot {
    if !consent.media {
        return PublicSnapshot::default();
    }
    let media = observation.and_then(|v| {
        let title = clean(v.title);
        let artist = clean(v.artist);
        if title.is_none() && artist.is_none() {
            return None;
        }
        let playing = v.playing?;
        let duration_ms = timing(v.duration_ms);
        let position_ms =
            timing(v.position_ms).map(|pos| duration_ms.map_or(pos, |dur| pos.min(dur)));
        Some(PublicMedia {
            title,
            artist,
            album: clean(v.album),
            playing,
            duration_ms,
            position_ms,
        })
    });
    PublicSnapshot { media }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn fixture() -> MediaObservation {
        MediaObservation {
            title: Some("Synthetic fixture".into()),
            playing: Some(true),
            ..Default::default()
        }
    }
    #[test]
    fn explicit_consent_required() {
        assert!(sanitize_media(Some(fixture()), Consent::default())
            .media()
            .is_none());
        let snapshot = sanitize_media(Some(fixture()), Consent { media: true });
        assert_eq!(snapshot.media().unwrap().title(), Some("Synthetic fixture"));
    }
    #[test]
    fn missing_title_or_artist_does_not_create_media() {
        assert!(sanitize_media(
            Some(MediaObservation {
                playing: Some(true),
                ..Default::default()
            }),
            Consent { media: true }
        )
        .media()
        .is_none());
    }
    #[test]
    fn unknown_playback_does_not_become_playing_or_paused() {
        assert!(sanitize_media(
            Some(MediaObservation {
                playing: None,
                ..fixture()
            }),
            Consent { media: true }
        )
        .media()
        .is_none());
    }
    #[test]
    fn null_timing_and_actual_zero_remain_distinct() {
        let snapshot = sanitize_media(
            Some(MediaObservation {
                position_ms: Some(0),
                ..fixture()
            }),
            Consent { media: true },
        );
        let m = snapshot.media().unwrap();
        assert_eq!(m.duration_ms(), None);
        assert_eq!(m.position_ms(), Some(0));
    }
    #[test]
    fn sanitizes_text_and_clamps_position() {
        let snapshot = sanitize_media(
            Some(MediaObservation {
                title: Some("  Fixture\u{0000}  ".into()),
                artist: Some("字".repeat(400)),
                duration_ms: Some(50),
                position_ms: Some(100),
                ..fixture()
            }),
            Consent { media: true },
        );
        let m = snapshot.media().unwrap();
        assert_eq!(m.title(), Some("Fixture"));
        assert_eq!(m.artist().unwrap().chars().count(), 300);
        assert_eq!(m.position_ms(), Some(50));
    }
}

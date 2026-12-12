//! Shared record types (mirrors `CanonicalTrack`, `MatchScore`, ... in Swift).

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CoreMusicService {
    Spotify,
    AppleMusic,
}

pub const AVAIL_SPOTIFY: u32 = 1 << 0;
pub const AVAIL_APPLE: u32 = 1 << 1;

impl CoreMusicService {
    pub fn flag(self) -> u32 {
        match self {
            CoreMusicService::Spotify => AVAIL_SPOTIFY,
            CoreMusicService::AppleMusic => AVAIL_APPLE,
        }
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreTrack {
    pub id: String,
    pub title: String,
    pub artist: String,
    pub album: Option<String>,
    pub duration_seconds: Option<i64>,
    pub is_explicit: Option<bool>,
    pub isrc: Option<String>,
    pub spotify_id: Option<String>,
    pub apple_id: Option<String>,
    /// `AvailabilityFlags.rawValue` (1 = Spotify, 2 = Apple Music)
    pub availability: u32,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreSpotifyTrackRef {
    pub id: String,
    pub name: String,
    pub artist_names: Vec<String>,
    pub album_name: Option<String>,
    pub duration_ms: Option<i64>,
    pub is_explicit: Option<bool>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreSpotifyPlaylistRef {
    pub id: String,
    pub name: String,
    pub owner: Option<String>,
    pub description: Option<String>,
    pub track_refs: Vec<CoreSpotifyTrackRef>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreAppleTrackRef {
    pub id: String,
    pub name: String,
    pub artist_name: String,
    pub album_name: Option<String>,
    pub duration_ms: Option<i64>,
    pub is_explicit: Option<bool>,
    pub isrc: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreApplePlaylistRef {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub track_refs: Vec<CoreAppleTrackRef>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreCanonicalPlaylist {
    pub id: String,
    pub name: String,
    pub owner: Option<String>,
    pub description: Option<String>,
    pub track_ids: Vec<String>,
    pub source_spotify_id: Option<String>,
    pub source_apple_id: Option<String>,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreNormalizedKey {
    pub title_key: String,
    pub artist_key: String,
    pub album_key: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct CoreMatchWeights {
    pub title: f64,
    pub artist: f64,
    pub album: f64,
    pub duration: f64,
}

impl Default for CoreMatchWeights {
    fn default() -> Self {
        Self {
            title: 0.40,
            artist: 0.35,
            album: 0.15,
            duration: 0.10,
        }
    }
}

#[uniffi::export]
pub fn core_default_weights() -> CoreMatchWeights {
    CoreMatchWeights::default()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum CoreMatchMethod {
    Isrc,
    ExactMetadata,
    Fuzzy,
    Manual,
    Fingerprint,
}

#[derive(Debug, Clone, Copy, PartialEq, uniffi::Record)]
pub struct CoreMatchComponents {
    pub title_score: f64,
    pub artist_score: f64,
    pub album_score: f64,
    pub duration_score: f64,
    pub isrc_bonus: f64,
}

#[derive(Debug, Clone, PartialEq, uniffi::Record)]
pub struct CoreMatchScore {
    pub candidate_id: String,
    pub score: f64,
    pub components: CoreMatchComponents,
    pub method: CoreMatchMethod,
}

impl CoreMatchScore {
    pub fn is_auto_match(&self) -> bool {
        self.score >= 0.85
    }
    pub fn is_ambiguous(&self) -> bool {
        self.score >= 0.65 && self.score < 0.85
    }
}

#[derive(Debug, Clone, PartialEq, uniffi::Enum)]
pub enum CoreMatchDecision {
    Auto { candidate: CoreMatchScore },
    Ambiguous { candidates: Vec<CoreMatchScore> },
    NoMatch,
    Skipped,
}

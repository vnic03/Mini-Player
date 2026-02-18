#[derive(Debug, Clone)]
pub struct NowPlaying {
    pub artist: String,
    pub track: String,
    pub album: String,
    pub cover_url: Option<String>,
    pub progress_ms: u64,
    pub duration_ms: u64,
    pub is_playing: bool,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub tracks_total: u32,
    pub uri: String,
}

#[derive(Debug, Clone)]
#[allow(dead_code)]
pub struct PlaylistTrack {
    pub id: Option<String>,
    pub uri: Option<String>,
    pub name: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub is_local: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatState {
    Off,
    Track,
    Context,
}

impl RepeatState {
    pub fn from_api(s: &str) -> Option<Self> {
        match s {
            "off" => Some(Self::Off),
            "track" => Some(Self::Track),
            "context" => Some(Self::Context),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlaybackState {
    pub shuffle: bool,
    pub repeat: RepeatState,
}

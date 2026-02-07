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
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub tracks_total: u32,
    pub uri: String,
}

#[derive(Debug, Clone)]
pub struct PlaylistTrack {
    pub id: Option<String>,
    pub uri: Option<String>,
    pub name: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub is_local: bool,
}

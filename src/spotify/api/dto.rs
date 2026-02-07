use serde::Deserialize;

#[derive(Debug, Deserialize)]
pub(crate) struct Page<T> {
    pub(crate) items: Vec<T>,
    pub(crate) next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PlaylistItem {
    pub(crate) id: String,
    pub(crate) name: String,
    pub(crate) uri: String,
    pub(crate) owner: Owner,
    pub(crate) tracks: TracksInfo,
}

#[derive(Debug, Deserialize)]
pub(crate) struct Owner {
    pub(crate) display_name: Option<String>,
    pub(crate) id: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TracksInfo {
    pub(crate) total: u32,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PlaylistItemsPage {
    pub(crate) items: Vec<PlaylistItemWrapper>,
    pub(crate) next: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct PlaylistItemWrapper {
    pub(crate) track: Option<TrackObject>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct TrackObject {
    pub(crate) id: Option<String>,
    pub(crate) uri: Option<String>,
    pub(crate) name: String,
    pub(crate) duration_ms: u64,
    pub(crate) is_local: bool,
    pub(crate) album: AlbumObject,
    pub(crate) artists: Vec<ArtistObject>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct AlbumObject {
    pub(crate) name: String,
}

#[derive(Debug, Deserialize)]
pub(crate) struct ArtistObject {
    pub(crate) name: String,
}

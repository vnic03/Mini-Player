mod dto;
mod error;
mod models;
mod parse;
mod player;
mod playlists;

pub use error::ApiError;
pub use models::{NowPlaying, PlaybackState, Playlist, PlaylistTrack, RepeatState};

// Re-export
pub use player::{
    currently_playing, get_device_id, next_track, pause, play, play_in_context, playback_state,
    previous_track, set_repeat, set_shuffle,
};
pub use playlists::{playlist_tracks_all, playlist_tracks_page, playlists_all, playlists_page};

pub(crate) const CURRENTLY_PLAYING_URL: &str =
    "https://api.spotify.com/v1/me/player/currently-playing";
pub(crate) const PLAYER_URL: &str = "https://api.spotify.com/v1/me/player";
pub(crate) const SHUFFLE_URL: &str = "https://api.spotify.com/v1/me/player/shuffle";
pub(crate) const REPEAT_URL: &str = "https://api.spotify.com/v1/me/player/repeat";
pub(crate) const PLAY_URL: &str = "https://api.spotify.com/v1/me/player/play";
pub(crate) const PAUSE_URL: &str = "https://api.spotify.com/v1/me/player/pause";
pub(crate) const NEXT_URL: &str = "https://api.spotify.com/v1/me/player/next";
pub(crate) const PREV_URL: &str = "https://api.spotify.com/v1/me/player/previous";
pub(crate) const DEVICES_URL: &str = "https://api.spotify.com/v1/me/player/devices";
pub(crate) const PLAYLISTS_URL: &str = "https://api.spotify.com/v1/me/playlists";
pub(crate) const PLAYLIST_ITEMS_URL: &str =
    "https://api.spotify.com/v1/playlists/{playlist_id}/tracks";

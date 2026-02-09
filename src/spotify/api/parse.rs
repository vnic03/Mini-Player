use crate::spotify::api::ApiError;
use crate::spotify::api::dto::{PlaylistItem, TrackObject};
use crate::spotify::api::models::{
    NowPlaying, PlaybackState, Playlist, PlaylistTrack, RepeatState,
};

const UNKNOWN: &str = "?";

pub(crate) fn parse_now_playing(v: &serde_json::Value) -> Result<Option<NowPlaying>, ApiError> {
    if v["item"].is_null() {
        return Ok(None);
    }

    let item = &v["item"];

    let track = item["name"].as_str().unwrap_or(UNKNOWN);
    let album = item["album"]["name"].as_str().unwrap_or(UNKNOWN);

    let artist = item["artists"]
        .as_array()
        .and_then(|artists| artists.first())
        .and_then(|a| a["name"].as_str())
        .unwrap_or(UNKNOWN);

    let cover_url = item["album"]["images"]
        .as_array()
        .and_then(|imgs| imgs.first())
        .and_then(|img| img["url"].as_str())
        .map(str::to_owned);

    let progress_ms = v["progress_ms"].as_u64().unwrap_or(0);
    let duration_ms = item["duration_ms"].as_u64().unwrap_or(0);
    let is_playing = v["is_playing"].as_bool().unwrap_or(false);

    Ok(Some(NowPlaying {
        artist: artist.to_owned(),
        track: track.to_owned(),
        album: album.to_owned(),
        cover_url,
        progress_ms,
        duration_ms,
        is_playing,
    }))
}

pub(crate) fn playlist_item_to_playlist(p: PlaylistItem) -> Playlist {
    let owner = p
        .owner
        .display_name
        .or(p.owner.id)
        .unwrap_or_else(|| UNKNOWN.to_string());

    Playlist {
        id: p.id,
        name: p.name,
        uri: p.uri,
        owner,
        tracks_total: p.tracks.total,
    }
}

pub(crate) fn track_object_to_playlist_track(t: TrackObject) -> PlaylistTrack {
    let artist = t
        .artists
        .first()
        .map(|a| a.name.clone())
        .unwrap_or_else(|| UNKNOWN.to_string());

    PlaylistTrack {
        id: t.id,
        uri: t.uri,
        name: t.name,
        artist,
        album: t.album.name,
        duration_ms: t.duration_ms,
        is_local: t.is_local,
    }
}

pub fn parse_playback_state(v: &serde_json::Value) -> Result<PlaybackState, ApiError> {
    let shuffle = v["shuffle_state"].as_bool().ok_or_else(|| {
        ApiError::Other(anyhow::anyhow!(
            "missing shuffle_state in /me/player response"
        ))
    })?;

    let repeat_str = v["repeat_state"].as_str().ok_or_else(|| {
        ApiError::Other(anyhow::anyhow!(
            "missing repeat_state in /me/player response"
        ))
    })?;

    let repeat = RepeatState::from_api(repeat_str)
        .ok_or_else(|| ApiError::Other(anyhow::anyhow!("unknown repeat_state: {repeat_str}")))?;

    Ok(PlaybackState { shuffle, repeat })
}

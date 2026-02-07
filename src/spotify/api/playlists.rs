use reqwest::blocking::Client;

use crate::spotify::api::dto::{Page, PlaylistItem, PlaylistItemsPage};
use crate::spotify::api::error::{check_error_code, map_reqwest_err};
use crate::spotify::api::parse::{playlist_item_to_playlist, track_object_to_playlist_track};
use crate::spotify::api::{ApiError, Playlist, PlaylistTrack};
use crate::spotify::api::{PLAYLIST_ITEMS_URL, PLAYLISTS_URL};

pub fn playlists_page(
    client: &Client,
    access_token: &str,
    limit: u32,
    offset: u32,
) -> std::result::Result<(Vec<Playlist>, Option<String>), ApiError> {
    let resp = client
        .get(PLAYLISTS_URL)
        .bearer_auth(access_token)
        .query(&[("limit", limit), ("offset", offset)])
        .send()
        .map_err(map_reqwest_err)?;

    let status = resp.status().as_u16();
    check_error_code(status)?;

    let page: Page<PlaylistItem> = resp
        .error_for_status()
        .map_err(map_reqwest_err)?
        .json()
        .map_err(map_reqwest_err)?;

    let playlists = page
        .items
        .into_iter()
        .map(playlist_item_to_playlist)
        .collect::<Vec<_>>();

    Ok((playlists, page.next))
}

pub fn playlists_all(
    client: &Client,
    access_token: &str,
) -> std::result::Result<Vec<Playlist>, ApiError> {
    let mut out = Vec::new();
    let mut offset: u32 = 0;
    let limit: u32 = 50;

    loop {
        let (mut chunk, next) = playlists_page(client, access_token, limit, offset)?;
        out.append(&mut chunk);

        if next.is_none() {
            break;
        }
        offset += limit;
    }

    Ok(out)
}

pub fn playlist_tracks_page(
    client: &Client,
    access_token: &str,
    playlist_id: &str,
    limit: u32,
    offset: u32,
) -> std::result::Result<(Vec<PlaylistTrack>, Option<String>), ApiError> {
    let url = PLAYLIST_ITEMS_URL.replace("{playlist_id}", playlist_id);

    let resp = client
        .get(url)
        .bearer_auth(access_token)
        .query(&[("limit", limit), ("offset", offset)])
        .send()
        .map_err(map_reqwest_err)?;

    let status = resp.status().as_u16();
    check_error_code(status)?;

    let page: PlaylistItemsPage = resp
        .error_for_status()
        .map_err(map_reqwest_err)?
        .json()
        .map_err(map_reqwest_err)?;

    let mut out = Vec::new();

    for it in page.items {
        let Some(t) = it.track else {
            continue; // deleted/unavailable
        };
        out.push(track_object_to_playlist_track(t));
    }

    Ok((out, page.next))
}

pub fn playlist_tracks_all(
    client: &Client,
    access_token: &str,
    playlist_id: &str,
) -> std::result::Result<Vec<PlaylistTrack>, ApiError> {
    let mut out = Vec::new();
    let mut offset: u32 = 0;
    let limit: u32 = 100;

    loop {
        let (mut chunk, next) =
            playlist_tracks_page(client, access_token, playlist_id, limit, offset)?;
        out.append(&mut chunk);

        if next.is_none() {
            break;
        }
        offset += limit;
    }

    Ok(out)
}

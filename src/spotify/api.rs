use anyhow::anyhow;
use reqwest::blocking::{Client, RequestBuilder};

const CURRENTLY_PLAYING_URL: &str = "https://api.spotify.com/v1/me/player/currently-playing";
const PLAY_URL: &str = "https://api.spotify.com/v1/me/player/play";
const PAUSE_URL: &str = "https://api.spotify.com/v1/me/player/pause";
const NEXT_URL: &str = "https://api.spotify.com/v1/me/player/next";
const PREV_URL: &str = "https://api.spotify.com/v1/me/player/previous";
const DEVICES_URL: &str = "https://api.spotify.com/v1/me/player/devices";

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

#[derive(Debug)]
pub enum ApiError {
    Unauthorized,
    Forbidden(String),
    NotFound,
    Other(anyhow::Error),
}

fn map_reqwest_err(e: reqwest::Error) -> ApiError {
    ApiError::Other(anyhow!(e))
}

fn with_device_id(req: RequestBuilder, device_id: Option<&str>) -> RequestBuilder {
    if let Some(d) = device_id {
        req.query(&[("device_id", d)])
    } else {
        req
    }
}

pub fn currently_playing(
    client: &Client,
    access_token: &str,
) -> std::result::Result<Option<NowPlaying>, ApiError> {
    let resp = client
        .get(CURRENTLY_PLAYING_URL)
        .bearer_auth(access_token)
        .send()
        .map_err(map_reqwest_err)?;

    let status = resp.status().as_u16();
    if status == 204 {
        return Ok(None);
    }
    check_error_code(status)?;

    let v: serde_json::Value = resp
        .error_for_status()
        .map_err(map_reqwest_err)?
        .json()
        .map_err(map_reqwest_err)?;

    parse_now_playing(&v)
}

fn parse_now_playing(v: &serde_json::Value) -> std::result::Result<Option<NowPlaying>, ApiError> {
    if v["item"].is_null() {
        return Ok(None);
    }

    let item = &v["item"];

    let track = item["name"].as_str().unwrap_or("?");
    let album = item["album"]["name"].as_str().unwrap_or("?");

    let artist = item["artists"]
        .as_array()
        .and_then(|a| a.first())
        .and_then(|a0| a0["name"].as_str())
        .unwrap_or("?");

    let cover_url = item["album"]["images"]
        .as_array()
        .and_then(|imgs| imgs.first())
        .and_then(|img| img["url"].as_str())
        .map(|s| s.to_string());

    let progress_ms = v["progress_ms"].as_u64().unwrap_or(0);
    let duration_ms = item["duration_ms"].as_u64().unwrap_or(0);
    let is_playing = v["is_playing"].as_bool().unwrap_or(false);

    Ok(Some(NowPlaying {
        artist: artist.to_string(),
        track: track.to_string(),
        album: album.to_string(),
        cover_url,
        progress_ms,
        duration_ms,
        is_playing,
    }))
}

pub fn get_device_id(
    client: &Client,
    access_token: &str,
) -> std::result::Result<Option<String>, ApiError> {
    let resp = client
        .get(DEVICES_URL)
        .bearer_auth(access_token)
        .send()
        .map_err(map_reqwest_err)?;

    check_error_code(resp.status().as_u16())?;

    let v: serde_json::Value = resp
        .error_for_status()
        .map_err(map_reqwest_err)?
        .json()
        .map_err(map_reqwest_err)?;

    Ok(pick_device_id(&v))
}

fn pick_device_id(v: &serde_json::Value) -> Option<String> {
    let devices = v["devices"].as_array().map(Vec::as_slice).unwrap_or(&[]);

    let active = devices
        .iter()
        .find(|d| d["is_active"].as_bool().unwrap_or(false))
        .and_then(|d| d["id"].as_str());

    let first = devices.first().and_then(|d| d["id"].as_str());

    active.or(first).map(|s| s.to_string())
}

pub fn play(
    client: &Client,
    access_token: &str,
    device_id: Option<&str>,
) -> std::result::Result<u16, ApiError> {
    let req = client.put(PLAY_URL).bearer_auth(access_token).body("");
    simple_request(with_device_id(req, device_id))
}

pub fn pause(
    client: &Client,
    access_token: &str,
    device_id: Option<&str>,
) -> std::result::Result<u16, ApiError> {
    let req = client.put(PAUSE_URL).bearer_auth(access_token).body("");
    simple_request(with_device_id(req, device_id))
}

pub fn next_track(
    client: &Client,
    access_token: &str,
    device_id: Option<&str>,
) -> std::result::Result<u16, ApiError> {
    let req = client.post(NEXT_URL).bearer_auth(access_token).body("");
    simple_request(with_device_id(req, device_id))
}

pub fn previous_track(
    client: &Client,
    access_token: &str,
    device_id: Option<&str>,
) -> std::result::Result<u16, ApiError> {
    let req = client.post(PREV_URL).bearer_auth(access_token).body("");
    simple_request(with_device_id(req, device_id))
}

fn check_error_code(status: u16) -> Result<(), ApiError> {
    match status {
        401 => Err(ApiError::Unauthorized),
        403 => Err(ApiError::Forbidden(
            "403 Forbidden (Scopes/Device prüfen)".to_string(),
        )),
        404 => Err(ApiError::NotFound),
        _ => Ok(()),
    }
}

fn simple_request(req: RequestBuilder) -> std::result::Result<u16, ApiError> {
    let resp = req.send().map_err(map_reqwest_err)?;
    let status = resp.status().as_u16();
    check_error_code(status)?;
    Ok(status)
}

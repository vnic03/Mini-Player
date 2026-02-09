use reqwest::blocking::{Client, RequestBuilder};

use crate::spotify::api::ApiError;
use crate::spotify::api::error::{check_error_code, map_reqwest_err};
use crate::spotify::api::parse::{parse_now_playing, parse_playback_state};
use crate::spotify::api::{
    CURRENTLY_PLAYING_URL, DEVICES_URL, NEXT_URL, PAUSE_URL, PLAY_URL, PLAYER_URL, PREV_URL,
    REPEAT_URL, SHUFFLE_URL,
};

fn with_device_id(req: RequestBuilder, device_id: Option<&str>) -> RequestBuilder {
    if let Some(d) = device_id {
        req.query(&[("device_id", d)])
    } else {
        req
    }
}

fn simple_request(req: RequestBuilder) -> std::result::Result<u16, ApiError> {
    let resp = req.send().map_err(map_reqwest_err)?;
    let status = resp.status().as_u16();
    check_error_code(status)?;
    Ok(status)
}

pub fn currently_playing(
    client: &Client,
    access_token: &str,
) -> std::result::Result<Option<crate::spotify::api::NowPlaying>, ApiError> {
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

    let ok = |d: &&serde_json::Value| {
        d["id"].as_str().is_some() && !d["is_restricted"].as_bool().unwrap_or(false)
    };

    let active = devices
        .iter()
        .filter(ok)
        .find(|d| d["is_active"].as_bool().unwrap_or(false))
        .and_then(|d| d["id"].as_str());

    let first_ok = devices
        .iter()
        .filter(ok)
        .next()
        .and_then(|d| d["id"].as_str());

    active.or(first_ok).map(|s| s.to_string())
}

pub fn play(
    client: &Client,
    access_token: &str,
    device_id: Option<&str>,
) -> std::result::Result<u16, ApiError> {
    let req_with = with_device_id(
        client
            .put(PLAY_URL)
            .bearer_auth(access_token)
            .json(&serde_json::json!({})),
        device_id,
    );

    let req_without = client
        .put(PLAY_URL)
        .bearer_auth(access_token)
        .json(&serde_json::json!({}));

    match simple_request(req_with) {
        Ok(s) => Ok(s),
        Err(ApiError::Forbidden(_)) => simple_request(req_without),
        Err(e) => Err(e),
    }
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

pub fn play_in_context(
    client: &Client,
    access_token: &str,
    device_id: Option<&str>,
    context_uri: &str,
    offset_uri: Option<&str>,
) -> std::result::Result<u16, ApiError> {
    let mut body = serde_json::json!({
        "context_uri": context_uri,
    });

    if let Some(u) = offset_uri {
        body["offset"] = serde_json::json!({ "uri": u });
    }

    let req = client.put(PLAY_URL).bearer_auth(access_token).json(&body);

    simple_request(with_device_id(req, device_id))
}

pub fn playback_state(
    client: &Client,
    access_token: &str,
) -> std::result::Result<Option<crate::spotify::api::PlaybackState>, ApiError> {
    let resp = client
        .get(PLAYER_URL)
        .bearer_auth(access_token)
        .send()
        .map_err(map_reqwest_err)?;

    let status = resp.status().as_u16();
    check_error_code(status)?;

    let v: serde_json::Value = resp
        .error_for_status()
        .map_err(map_reqwest_err)?
        .json()
        .map_err(map_reqwest_err)?;

    parse_playback_state(&v).map(Some)
}

pub fn set_shuffle(
    client: &Client,
    access_token: &str,
    device_id: Option<&str>,
    state: bool,
) -> std::result::Result<u16, ApiError> {
    let req = client
        .put(SHUFFLE_URL)
        .bearer_auth(access_token)
        .query(&[("state", if state { "true" } else { "false" })])
        .body("");

    simple_request(with_device_id(req, device_id))
}

pub fn set_repeat(
    client: &Client,
    access_token: &str,
    device_id: Option<&str>,
    state: &str, // "off" | "context" | "track"
) -> std::result::Result<u16, ApiError> {
    let req = client
        .put(REPEAT_URL)
        .bearer_auth(access_token)
        .query(&[("state", state)])
        .body("");

    simple_request(with_device_id(req, device_id))
}

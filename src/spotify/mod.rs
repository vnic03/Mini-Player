use anyhow::{Result, anyhow};
use reqwest::blocking::Client;

use crate::{cache, config};

mod api;
mod auth;

pub use api::{NowPlaying, PlaybackState, Playlist, PlaylistTrack, RepeatState};

const EXPIRY_SAFETY_MARGIN_SECS: u64 = 30;

pub struct SpotifyClient {
    client_id: String,
    token_path: std::path::PathBuf,
    token: cache::TokenCache,
    http: Client,
}

impl SpotifyClient {
    /// Loads client_id from XDG config (~/.config/spotify-widget/config.toml)
    pub fn new() -> Result<Self> {
        let cfg = config::load()?;
        let client_id = cfg.client_id;

        cache::ensure_token_migrated()?;
        let token_path = cache::token_path()?;

        let token = if token_path.exists() {
            cache::load_token(&token_path)?
        } else {
            println!("No token found → starting OAuth login in your browser…");
            let t = auth::oauth_pkce_login(&client_id)?;
            cache::save_token(&token_path, &t)?;
            t
        };

        Ok(Self {
            client_id,
            token_path,
            token,
            http: Client::new(),
        })
    }

    pub fn refresh_if_needed(&mut self) -> Result<()> {
        if self.token_needs_refresh()? {
            self.refresh_and_persist()?;
        }
        Ok(())
    }

    pub fn force_refresh(&mut self) -> Result<()> {
        self.refresh_and_persist()
    }

    pub fn currently_playing(&mut self) -> Result<Option<NowPlaying>> {
        self.refresh_if_needed()?;

        match api::currently_playing(&self.http, &self.token.access_token) {
            Ok(v) => Ok(v),
            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                api::currently_playing(&self.http, &self.token.access_token)
                    .map_err(|e| anyhow!("API error after refresh: {:?}", e))
            }
            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(api::ApiError::NotFound) => Ok(None),
            Err(e) => Err(anyhow!(e)),
        }
    }

    // === Playlist ===

    pub fn playlists_page(
        &mut self,
        limit: u32,
        offset: u32,
    ) -> Result<(Vec<api::Playlist>, Option<String>)> {
        self.refresh_if_needed()?;

        match api::playlists_page(&self.http, &self.token.access_token, limit, offset) {
            Ok(v) => Ok(v),
            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                api::playlists_page(&self.http, &self.token.access_token, limit, offset)
                    .map_err(|e| anyhow!("API error after refresh: {:?}", e))
            }
            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(api::ApiError::NotFound) => Ok((vec![], None)),
            Err(e) => Err(anyhow!(e)),
        }
    }

    pub fn playlists_all(&mut self) -> Result<Vec<api::Playlist>> {
        self.refresh_if_needed()?;

        match api::playlists_all(&self.http, &self.token.access_token) {
            Ok(v) => Ok(v),
            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                api::playlists_all(&self.http, &self.token.access_token)
                    .map_err(|e| anyhow!("API error after refresh: {:?}", e))
            }
            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(api::ApiError::NotFound) => Ok(vec![]),
            Err(e) => Err(anyhow!(e)),
        }
    }

    pub fn playlist_tracks_page(
        &mut self,
        playlist_id: &str,
        limit: u32,
        offset: u32,
    ) -> Result<(Vec<api::PlaylistTrack>, Option<String>)> {
        self.refresh_if_needed()?;

        match api::playlist_tracks_page(
            &self.http,
            &self.token.access_token,
            playlist_id,
            limit,
            offset,
        ) {
            Ok(v) => Ok(v),
            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                api::playlist_tracks_page(
                    &self.http,
                    &self.token.access_token,
                    playlist_id,
                    limit,
                    offset,
                )
                .map_err(|e| anyhow!("API error after refresh: {:?}", e))
            }
            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(api::ApiError::NotFound) => Ok((vec![], None)),
            Err(e) => Err(anyhow!(e)),
        }
    }

    pub fn playlist_tracks_all(&mut self, playlist_id: &str) -> Result<Vec<api::PlaylistTrack>> {
        self.refresh_if_needed()?;

        match api::playlist_tracks_all(&self.http, &self.token.access_token, playlist_id) {
            Ok(v) => Ok(v),
            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                api::playlist_tracks_all(&self.http, &self.token.access_token, playlist_id)
                    .map_err(|e| anyhow!("API error after refresh: {:?}", e))
            }
            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(api::ApiError::NotFound) => Ok(vec![]),
            Err(e) => Err(anyhow!(e)),
        }
    }

    pub fn play_from_playlist(
        &mut self,
        playlist_uri: &str,
        track_uri: Option<&str>,
    ) -> Result<()> {
        self.refresh_if_needed()?;

        let dev = self.ensure_device_id()?;
        let res = api::play_in_context(
            &self.http,
            &self.token.access_token,
            dev.as_deref(),
            playlist_uri,
            track_uri,
        );

        match res {
            Ok(_) => Ok(()),

            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                let dev = self.ensure_device_id()?;
                api::play_in_context(
                    &self.http,
                    &self.token.access_token,
                    dev.as_deref(),
                    playlist_uri,
                    track_uri,
                )
                .map(|_| ())
                .map_err(|e| anyhow!("Play in context failed after refresh: {:?}", e))
            }

            Err(api::ApiError::NotFound) => {
                let dev = self.ensure_device_id()?;
                api::play_in_context(
                    &self.http,
                    &self.token.access_token,
                    dev.as_deref(),
                    playlist_uri,
                    track_uri,
                )
                .map(|_| ())
                .map_err(|e| anyhow!("Play in context failed after device retry: {:?}", e))
            }

            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(e) => Err(anyhow!(e)),
        }
    }

    // === Shuffle & Repeat ===

    pub fn playback_state(&mut self) -> Result<Option<api::PlaybackState>> {
        self.refresh_if_needed()?;

        match api::playback_state(&self.http, &self.token.access_token) {
            Ok(v) => Ok(v),
            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                api::playback_state(&self.http, &self.token.access_token)
                    .map_err(|e| anyhow!("API error after refresh: {:?}", e))
            }
            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(api::ApiError::NotFound) => Ok(None),
            Err(e) => Err(anyhow!(e)),
        }
    }

    pub fn set_shuffle(&mut self, state: bool) -> Result<()> {
        self.refresh_if_needed()?;
        let dev = self.ensure_device_id()?;
        if dev.is_none() {
            return Err(anyhow!(api::ApiError::NoDeviceAvailable));
        }

        let res = api::set_shuffle(&self.http, &self.token.access_token, dev.as_deref(), state);
        match res {
            Ok(_) => Ok(()),
            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                let dev = self.ensure_device_id()?;
                api::set_shuffle(&self.http, &self.token.access_token, dev.as_deref(), state)
                    .map(|_| ())
                    .map_err(|e| anyhow!("Shuffle failed after refresh: {:?}", e))
            }
            Err(api::ApiError::NotFound) => {
                std::thread::sleep(std::time::Duration::from_millis(300));
                let dev = self.ensure_device_id()?;
                api::set_shuffle(&self.http, &self.token.access_token, dev.as_deref(), state)
                    .map(|_| ())
                    .map_err(|e| anyhow!("Shuffle failed after device retry: {:?}", e))
            }
            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(e) => Err(anyhow!(e)),
        }
    }

    pub fn set_repeat(&mut self, state: api::RepeatState) -> Result<()> {
        self.refresh_if_needed()?;
        let dev = self.ensure_device_id()?;
        if dev.is_none() {
            return Err(anyhow!(api::ApiError::NoDeviceAvailable));
        }

        let state_str = match state {
            api::RepeatState::Off => "off",
            api::RepeatState::Context => "context",
            api::RepeatState::Track => "track",
        };

        let res = api::set_repeat(
            &self.http,
            &self.token.access_token,
            dev.as_deref(),
            state_str,
        );
        match res {
            Ok(_) => Ok(()),
            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                let dev = self.ensure_device_id()?;
                api::set_repeat(
                    &self.http,
                    &self.token.access_token,
                    dev.as_deref(),
                    state_str,
                )
                .map(|_| ())
                .map_err(|e| anyhow!("Repeat failed after refresh: {:?}", e))
            }
            Err(api::ApiError::NotFound) => {
                std::thread::sleep(std::time::Duration::from_millis(300));
                let dev = self.ensure_device_id()?;
                api::set_repeat(
                    &self.http,
                    &self.token.access_token,
                    dev.as_deref(),
                    state_str,
                )
                .map(|_| ())
                .map_err(|e| anyhow!("Repeat failed after device retry: {:?}", e))
            }
            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(e) => Err(anyhow!(e)),
        }
    }

    // ---- Controls ----

    pub fn play(&mut self) -> Result<()> {
        self.control_with_device_retry("Play", api::play)
    }

    pub fn pause(&mut self) -> Result<()> {
        self.control_with_device_retry("Pause", api::pause)
    }

    pub fn next(&mut self) -> Result<()> {
        self.control_with_device_retry("Next", api::next_track)
    }

    pub fn prev(&mut self) -> Result<()> {
        self.control_with_device_retry("Prev", api::previous_track)
    }

    // ---- internals ----

    fn token_needs_refresh(&self) -> Result<bool> {
        let now = cache::unix_now()?;
        let expiry = self
            .token
            .obtained_at_unix
            .saturating_add(self.token.expires_in);
        Ok(now + EXPIRY_SAFETY_MARGIN_SECS >= expiry)
    }

    fn refresh_and_persist(&mut self) -> Result<()> {
        let res =
            auth::refresh_access_token(&self.http, &self.client_id, &self.token.refresh_token);

        match res {
            Ok((new_access, new_expires, new_refresh)) => {
                self.token.access_token = new_access;
                self.token.expires_in = new_expires;
                self.token.obtained_at_unix = cache::unix_now()?;

                if let Some(rt) = new_refresh {
                    self.token.refresh_token = rt;
                }

                cache::save_token(&self.token_path, &self.token)?;
                Ok(())
            }

            Err(e) => {
                if e.to_string().contains("SPOTIFY_INVALID_GRANT") {
                    let _ = std::fs::remove_file(&self.token_path);

                    let t = auth::oauth_pkce_login(&self.client_id)?;
                    cache::save_token(&self.token_path, &t)?;
                    self.token = t;

                    return Ok(());
                }

                Err(e)
            }
        }
    }

    fn control_with_device_retry<F>(&mut self, name: &str, mut f: F) -> Result<()>
    where
        F: FnMut(&Client, &str, Option<&str>) -> std::result::Result<u16, api::ApiError>,
    {
        self.refresh_if_needed()?;

        let dev = self.ensure_device_id()?;
        if dev.is_none() {
            return Err(anyhow!(api::ApiError::NoDeviceAvailable));
        }

        let res = f(&self.http, &self.token.access_token, dev.as_deref());

        match res {
            Ok(_) => Ok(()),

            Err(api::ApiError::Unauthorized) => {
                self.refresh_and_persist()?;
                let dev = self.ensure_device_id()?;
                f(&self.http, &self.token.access_token, dev.as_deref())
                    .map(|_| ())
                    .map_err(|e| anyhow!("{name} failed after refresh: {:?}", e))
            }

            Err(api::ApiError::NotFound) => {
                std::thread::sleep(std::time::Duration::from_millis(300));

                let dev = self.ensure_device_id()?;
                if dev.is_none() {
                    return Err(anyhow!(api::ApiError::NoDeviceAvailable));
                }
                f(&self.http, &self.token.access_token, dev.as_deref())
                    .map(|_| ())
                    .map_err(|e| anyhow!("{name} failed after device retry: {:?}", e))
            }

            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
            Err(e) => Err(anyhow!(e)),
        }
    }

    fn ensure_device_id(&mut self) -> Result<Option<String>> {
        api::get_device_id(&self.http, &self.token.access_token)
            .map_err(|e| anyhow!("get_device_id failed: {:?}", e))
    }
}

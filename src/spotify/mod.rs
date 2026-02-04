use anyhow::{Result, anyhow};
use reqwest::blocking::Client;

use crate::{cache, config};

mod api;
mod auth;

pub use api::NowPlaying;

const EXPIRY_SAFETY_MARGIN_SECS: u64 = 30;

pub struct SpotifyClient {
    client_id: String,
    token_path: std::path::PathBuf,
    token: cache::TokenCache,
    http: Client,
    last_device_id: Option<String>,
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
            last_device_id: None,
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
                // Device stale -> device cache reset -> get new device_id -> retry
                self.last_device_id = None;
                let dev = self.ensure_device_id()?;
                f(&self.http, &self.token.access_token, dev.as_deref())
                    .map(|_| ())
                    .map_err(|e| anyhow!("{name} failed after device retry: {:?}", e))
            }

            Err(api::ApiError::Forbidden(msg)) => Err(anyhow!(msg)),
            Err(api::ApiError::Other(e)) => Err(e),
        }
    }

    fn ensure_device_id(&mut self) -> Result<Option<String>> {
        if self.last_device_id.is_some() {
            return Ok(self.last_device_id.clone());
        }

        let dev = api::get_device_id(&self.http, &self.token.access_token)
            .map_err(|e| anyhow!("get_device_id failed: {:?}", e))?;
        self.last_device_id = dev.clone();
        Ok(dev)
    }
}

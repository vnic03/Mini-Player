//! Application configuration loading.
//!
//! This module handles loading the application's configuration from the
//! XDG config directory (e.g. `~/.config/spotify-widget/config.toml`).
//!
//! The configuration file is expected to contain the Spotify `client_id`
//! required for OAuth authentication.
use anyhow::{Context, Result, anyhow};
use directories::ProjectDirs;
use serde::Deserialize;
use std::{fs, path::PathBuf};

#[derive(Debug, Deserialize)]
pub struct AppConfig {
    pub client_id: String,
}

pub fn app_config_dir() -> Result<PathBuf> {
    let proj = ProjectDirs::from("dev", "v-nic03", "spotify-widget")
        .ok_or_else(|| anyhow!("Could not determine project directories"))?;

    let dir = proj.config_dir().to_path_buf();
    fs::create_dir_all(&dir).context("Failed to create app config dir")?;
    Ok(dir)
}

pub fn config_path() -> Result<PathBuf> {
    Ok(app_config_dir()?.join("config.toml"))
}

pub fn load() -> Result<AppConfig> {
    // XDG config file
    let path = config_path()?;
    let raw = fs::read_to_string(&path).with_context(|| {
        format!(
            "Missing config. Create it at {:?} with:\n\nclient_id = \"SPOTIFY_CLIENT_ID\"",
            path
        )
    })?;

    let cfg: AppConfig =
        toml::from_str(&raw).with_context(|| format!("Invalid TOML in {:?}", path))?;

    if cfg.client_id.trim().is_empty() {
        return Err(anyhow!("client_id is empty in {:?}", path));
    }

    Ok(cfg)
}

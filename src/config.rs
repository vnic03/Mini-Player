use anyhow::{Context, Result, anyhow};
use serde::Deserialize;
use std::{fs, path::PathBuf};

use crate::app;

#[derive(Debug, Deserialize)]
pub struct AppConfig {
    pub client_id: String,
}

pub fn config_path() -> Result<PathBuf> {
    Ok(app::app_config_dir()?.join("config.toml"))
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

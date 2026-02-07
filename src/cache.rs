//! Persistent cache for Spotify OAuth tokens.
//!
//! This module stores the OAuth access token, refresh token, and expiry metadata
//! on disk to avoid re-running the OAuth login flow on every application start.
//!
//! The cache is stored inside the application's XDG config directory
//! (e.g. `~/.config/spotify-widget/token.json`).
//!
//! On startup, an automatic migration from a legacy token path is performed
//! if a cached token already exists.
use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use std::{
    fs,
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

use crate::config;

#[derive(Debug, Serialize, Deserialize)]
pub struct TokenCache {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
    pub obtained_at_unix: u64,
}

pub fn token_path() -> Result<PathBuf> {
    Ok(config::app_config_dir()?.join("token.json"))
}

fn legacy_token_path() -> PathBuf {
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    Path::new(&home)
        .join(".config")
        .join("spotify-widget")
        .join("token.json")
}

pub fn ensure_token_migrated() -> Result<()> {
    let new_path = token_path()?;
    if new_path.exists() {
        return Ok(());
    }

    let old_path = legacy_token_path();
    if old_path.exists() {
        if let Some(parent) = new_path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create parent dir {:?}", parent))?;
        }
        fs::copy(&old_path, &new_path)?;
        println!("Token migrated: {:?} -> {:?}", old_path, new_path);
    }

    Ok(())
}

pub fn load_token(path: &PathBuf) -> Result<TokenCache> {
    let s = fs::read_to_string(path)
        .with_context(|| format!("Failed to read token file {:?}", path))?;
    serde_json::from_str(&s).context("Failed to parse token JSON")
}

pub fn save_token(path: &PathBuf, token: &TokenCache) -> Result<()> {
    let s = serde_json::to_string_pretty(token).context("Failed to serialize token JSON")?;
    fs::write(path, s).with_context(|| format!("Failed to write token file {:?}", path))?;
    Ok(())
}

pub fn unix_now() -> Result<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

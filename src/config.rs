//! Application configuration loading.
//!
//! This module handles loading the application's configuration from the
//! XDG config directory (e.g. `~/.config/mini-player/config.toml`).
//! If it doesn't exist it will ask the user for the `client_id`
//!
//! The configuration file is expected to contain the Spotify `client_id`
//! required for OAuth authentication.
use anyhow::{Context, Result, anyhow};
use directories::ProjectDirs;
use serde::Deserialize;
use std::{
    fs,
    io::{self, Write},
    path::PathBuf,
};

#[derive(Debug, Deserialize)]
pub struct AppConfig {
    pub client_id: String,
}

pub fn app_config_dir() -> Result<PathBuf> {
    let proj = ProjectDirs::from("dev", "v-nic03", "mini-player")
        .ok_or_else(|| anyhow!("Could not determine project directories"))?;

    let dir = proj.config_dir().to_path_buf();
    fs::create_dir_all(&dir).context("Failed to create app config dir")?;
    Ok(dir)
}

pub fn config_path() -> Result<PathBuf> {
    Ok(app_config_dir()?.join("config.toml"))
}

fn create_config_interactive(path: &PathBuf) -> Result<()> {
    println!();
    println!("No config file found.");
    println!("Please insert your Spotify client ID.");
    println!(
        "(Create one in the Spotify Developer Dashboard if needed): https://developer.spotify.com/dashboard"
    );
    println!();

    for attempt in 1..=3 {
        print!("client_id [{} / 3]: ", attempt);
        io::stdout().flush().context("Failed to flush stdout")?;

        let mut input = String::new();
        io::stdin()
            .read_line(&mut input)
            .context("Failed to read client_id from stdin")?;

        let client_id = input.trim();

        // very small sanity check
        let looks_ok = client_id.len() >= 16
            && client_id.len() <= 128
            && !client_id.contains(char::is_whitespace);

        if !looks_ok {
            println!("Invalid client_id (too short/long or contains spaces). Try again.");
            continue;
        }

        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)
                .with_context(|| format!("Failed to create config dir {:?}", parent))?;
        }

        let content = format!("client_id = \"{}\"\n", client_id);
        fs::write(path, content)
            .with_context(|| format!("Failed to write config file {:?}", path))?;

        println!("Config saved to {:?}", path);
        println!();
        return Ok(());
    }

    Err(anyhow!(
        "Failed to create config: invalid client_id entered too many times"
    ))
}

pub fn ensure_config_exists() -> Result<PathBuf> {
    let path = config_path()?;

    if !path.exists() {
        create_config_interactive(&path)?;
    }
    Ok(path)
}

pub fn load() -> Result<AppConfig> {
    let path = ensure_config_exists()?;

    let raw = fs::read_to_string(&path)
        .with_context(|| format!("Failed to read config file {:?}", path))?;

    let cfg: AppConfig =
        toml::from_str(&raw).with_context(|| format!("Invalid TOML in {:?}", path))?;

    if cfg.client_id.trim().is_empty() {
        return Err(anyhow!("client_id is empty in {:?}", path));
    }

    Ok(cfg)
}

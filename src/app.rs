use anyhow::{Context, Result, anyhow};
use directories::ProjectDirs;
use std::{
    fs,
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::spotify::{NowPlaying, SpotifyClient};
use crate::ui::cover;

pub struct App {
    pub spotify: SpotifyClient,

    pub now: Option<NowPlaying>,
    pub cover_file: Option<PathBuf>,
    last_cover_url: Option<String>,
    pub cover_dirty: bool,

    pub status: String,

    last_fetch: Instant,
    last_tick: Instant,

    // smooth progress
    progress_anchor_ms: u64,
    progress_anchor_instant: Instant,
}

impl App {
    pub fn new() -> Result<Self> {
        let spotify = SpotifyClient::new()?;

        Ok(Self {
            spotify,
            now: None,
            cover_file: None,
            last_cover_url: None,
            cover_dirty: true,
            status: "Ready".to_string(),
            last_fetch: Instant::now() - Duration::from_secs(10),
            last_tick: Instant::now(),
            progress_anchor_ms: 0,
            progress_anchor_instant: Instant::now(),
        })
    }

    pub fn tick(&mut self) {
        self.last_tick = Instant::now();
    }

    pub fn maybe_fetch(&mut self, interval: Duration) {
        if self.last_fetch.elapsed() < interval {
            return;
        }
        self.fetch_now_playing();
    }

    pub fn fetch_now_playing(&mut self) {
        self.last_fetch = Instant::now();

        match self.spotify.currently_playing() {
            Ok(v) => {
                self.now = v.clone();

                // cover state depends on "now"
                self.sync_cover_from_now();

                // status + progress anchor depend on fetched value (v)
                self.sync_playback_state_from_fetch(v);
            }
            Err(e) => {
                self.status = format!("Error: {e}");
            }
        }
    }

    pub fn force_refresh(&mut self) {
        match self.spotify.force_refresh() {
            Ok(_) => self.status = "Refreshed token".to_string(),
            Err(e) => self.status = format!("Refresh failed: {e}"),
        }
    }

    pub fn toggle_play_pause(&mut self) {
        let is_playing = self.now.as_ref().map(|n| n.is_playing).unwrap_or(false);

        let res = if is_playing {
            self.spotify.pause()
        } else {
            self.spotify.play()
        };

        match res {
            Ok(_) => {
                self.status = if is_playing {
                    "Paused".to_string()
                } else {
                    "Playing".to_string()
                };
                self.fetch_now_playing();
            }
            Err(e) => self.status = format!("Control error: {e}"),
        }
    }

    pub fn next_track(&mut self) {
        match self.spotify.next() {
            Ok(_) => {
                self.status = "Next".to_string();
                self.fetch_now_playing();
            }
            Err(e) => self.status = format!("Control error: {e}"),
        }
    }

    pub fn prev_track(&mut self) {
        match self.spotify.prev() {
            Ok(_) => {
                self.status = "Prev".to_string();
                self.fetch_now_playing();
            }
            Err(e) => self.status = format!("Control error: {e}"),
        }
    }

    pub fn computed_progress_ms(&self) -> u64 {
        let Some(np) = &self.now else {
            return 0;
        };
        if !np.is_playing {
            return np.progress_ms;
        }
        let delta = self.progress_anchor_instant.elapsed().as_millis() as u64;
        let p = self.progress_anchor_ms.saturating_add(delta);
        p.min(np.duration_ms)
    }

    // -----------------------
    // Internal helpers
    // -----------------------

    fn reset_cover_state(&mut self) {
        self.cover_file = None;
        self.last_cover_url = None;
        self.cover_dirty = true;
    }

    fn sync_cover_from_now(&mut self) {
        let Some(np) = &self.now else {
            self.reset_cover_state();
            return;
        };

        let Some(url) = np.cover_url.as_deref() else {
            self.reset_cover_state();
            return;
        };

        // only do work if cover URL changed
        if self.last_cover_url.as_deref() == Some(url) {
            return;
        }
        self.last_cover_url = Some(url.to_string());

        if !cover::is_kitty() {
            return;
        }

        let _ = cover::kitty_clear();
        match cover::download_cover(url) {
            Ok(p) => {
                self.cover_file = Some(p);
                self.cover_dirty = true;
            }
            Err(e) => {
                self.cover_file = None;
                self.cover_dirty = true;
                self.status = format!("Cover download failed: {e}");
            }
        }
    }

    fn sync_playback_state_from_fetch(&mut self, fetched: Option<NowPlaying>) {
        if let Some(np) = fetched {
            self.status = if np.is_playing {
                "Playing".to_string()
            } else {
                "Paused".to_string()
            };
            self.progress_anchor_ms = np.progress_ms;
            self.progress_anchor_instant = Instant::now();
        } else {
            self.status = "Not playing".to_string();
            self.progress_anchor_ms = 0;
            self.progress_anchor_instant = Instant::now();
        }
    }
}

pub fn app_config_dir() -> Result<PathBuf> {
    let proj = ProjectDirs::from("dev", "v-nic03", "spotify-widget")
        .ok_or_else(|| anyhow!("Could not determine project directories"))?;

    let dir = proj.config_dir().to_path_buf();
    fs::create_dir_all(&dir).context("Failed to create app config dir")?;
    Ok(dir)
}

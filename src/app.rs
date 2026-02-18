use anyhow::Result;
use std::{
    collections::HashMap,
    path::PathBuf,
    sync::mpsc::{self, Receiver, Sender},
    time::{Duration, Instant},
};

use crate::spotify::{NowPlaying, PlaybackState, PlaylistTrack, RepeatState, SpotifyClient};
use crate::ui::cover;

mod browser;
pub use browser::{BgMsg, BrowserFocus, BrowserState};

const INITIAL_LAST_FETCH_BACKDATE: Duration = Duration::from_secs(10);
pub const STATUS_TTL_ERROR: Duration = Duration::from_secs(3);
pub const STATUS_TTL_INFO: Duration = Duration::from_secs(2);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    NowPlaying,
    Browser,
}

pub struct App {
    pub spotify: SpotifyClient,

    pub view: View,
    pub browser: BrowserState,

    pub now: Option<NowPlaying>,

    pub playback: Option<PlaybackState>,

    pub cover_file: Option<PathBuf>,
    last_cover_url: Option<String>,
    pub cover_dirty: bool,

    pub status: String,
    status_until: Option<Instant>,

    last_fetch: Instant,
    last_tick: Instant,

    progress_anchor_ms: u64,
    progress_anchor_instant: Instant,

    // ---- caching and background ----
    tracks_cache: HashMap<String, Vec<PlaylistTrack>>,
    bg_tx: Sender<BgMsg>,
    bg_rx: Receiver<BgMsg>,
    loading_playlist_id: Option<String>,
}

impl App {
    pub fn new() -> Result<Self> {
        let (bg_tx, bg_rx) = mpsc::channel();

        Ok(Self {
            spotify: SpotifyClient::new()?,
            view: View::NowPlaying,
            browser: BrowserState::new(),
            now: None,
            playback: None,
            cover_file: None,
            last_cover_url: None,
            cover_dirty: true,
            status: "Ready".to_string(),
            status_until: None,
            last_fetch: Instant::now() - INITIAL_LAST_FETCH_BACKDATE,
            last_tick: Instant::now(),
            progress_anchor_ms: 0,
            progress_anchor_instant: Instant::now(),

            tracks_cache: HashMap::new(),
            bg_tx,
            bg_rx,
            loading_playlist_id: None,
        })
    }

    // ================= Core =================

    pub fn tick(&mut self) {
        self.last_tick = Instant::now();

        if let Some(until) = self.status_until {
            if Instant::now() >= until {
                self.status = "Ready".to_string();
                self.status_until = None;
            }
        }
        while let Ok(msg) = self.bg_rx.try_recv() {
            self.handle_bg_msg(msg);
        }
    }

    fn set_status(&mut self, msg: impl Into<String>, ttl: Duration) {
        self.status = msg.into();
        self.status_until = Some(Instant::now() + ttl);
    }

    pub fn maybe_fetch(&mut self, interval: Duration) {
        if self.last_fetch.elapsed() >= interval {
            self.fetch_now_playing();
        }
    }

    pub fn fetch_now_playing(&mut self) {
        self.last_fetch = Instant::now();

        // now playing
        match self.spotify.currently_playing() {
            Ok(v) => {
                self.now = v.clone();
                self.sync_cover_from_now();
                self.sync_playback_state(v);
            }
            Err(e) => self.set_status(format!("Error: {e}"), STATUS_TTL_ERROR),
        }

        // playback
        match self.spotify.playback_state() {
            Ok(st) => self.playback = st,
            Err(e) => self.set_status(format!("Playback Error: {e}"), STATUS_TTL_ERROR),
        }
    }

    pub fn force_refresh(&mut self) {
        match self.spotify.force_refresh() {
            Ok(_) => self.status = "Refreshed token".into(),
            Err(e) => self.set_status(format!("Refresh failed: {e}"), STATUS_TTL_ERROR),
        }
    }

    pub fn computed_progress_ms(&self) -> u64 {
        let Some(np) = &self.now else { return 0 };
        if !np.is_playing {
            return np.progress_ms;
        }
        let delta = self.progress_anchor_instant.elapsed().as_millis() as u64;
        (self.progress_anchor_ms + delta).min(np.duration_ms)
    }

    // ================= Playback =================

    pub fn toggle_shuffle(&mut self) {
        let cur = self.playback.as_ref().map(|p| p.shuffle).unwrap_or(false);
        let next = !cur;

        match self.spotify.set_shuffle(next) {
            Ok(_) => {
                self.set_status(
                    format!("Shuffle: {}", if next { "ON" } else { "OFF" }),
                    STATUS_TTL_INFO,
                );
                self.fetch_now_playing();
            }
            Err(e) => self.set_status(format!("Shuffle Error: {e}"), STATUS_TTL_ERROR),
        }
    }

    pub fn cycle_repeat(&mut self) {
        let cur = self
            .playback
            .as_ref()
            .map(|p| p.repeat)
            .unwrap_or(RepeatState::Off);

        let next = match cur {
            RepeatState::Off => RepeatState::Context,
            RepeatState::Context => RepeatState::Track,
            RepeatState::Track => RepeatState::Off,
        };

        match self.spotify.set_repeat(next) {
            Ok(_) => {
                let label = match next {
                    RepeatState::Off => "OFF",
                    RepeatState::Context => "CONTEXT",
                    RepeatState::Track => "TRACK",
                };
                self.set_status(format!("Repeat: {label}"), STATUS_TTL_INFO);
                self.fetch_now_playing();
            }
            Err(e) => self.set_status(format!("Repeat Error: {e}"), STATUS_TTL_ERROR),
        }
    }

    pub fn toggle_play_pause(&mut self) {
        let playing = self.now.as_ref().map(|n| n.is_playing).unwrap_or(false);
        let res = if playing {
            self.spotify.pause()
        } else {
            self.spotify.play()
        };

        match res {
            Ok(_) => self.fetch_now_playing(),
            Err(e) => self.set_status(format!("Control Error: {e}"), STATUS_TTL_ERROR),
        }
    }

    pub fn next_track(&mut self) {
        if self.spotify.next().is_ok() {
            self.fetch_now_playing();
        }
    }

    pub fn prev_track(&mut self) {
        if self.spotify.prev().is_ok() {
            self.fetch_now_playing();
        }
    }

    // ================= Cover =================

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
        if self.last_cover_url.as_deref() == Some(url) {
            return;
        }

        self.last_cover_url = Some(url.to_string());

        if cover::is_kitty() {
            let _ = cover::kitty_clear();
            if let Ok(p) = cover::download_cover(url) {
                self.cover_file = Some(p);
                self.cover_dirty = true;
            }
        }
    }

    fn sync_playback_state(&mut self, fetched: Option<NowPlaying>) {
        if let Some(np) = fetched {
            self.progress_anchor_ms = np.progress_ms;
            self.progress_anchor_instant = Instant::now();
        }
    }
}

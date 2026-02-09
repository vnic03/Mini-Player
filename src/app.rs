use anyhow::Result;
use ratatui::widgets::ListState;
use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use crate::spotify::{
    NowPlaying, PlaybackState, Playlist, PlaylistTrack, RepeatState, SpotifyClient,
};
use crate::ui::cover;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    NowPlaying,
    Browser,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BrowserFocus {
    Playlists,
    Tracks,
}

pub struct BrowserState {
    pub focus: BrowserFocus,

    pub playlists: Vec<Playlist>,
    pub playlists_state: ListState,
    pub playlists_offset: u32,
    pub playlists_next: Option<String>,

    pub tracks: Vec<PlaylistTrack>,
    pub tracks_state: ListState,
    pub tracks_offset: u32,
    pub tracks_next: Option<String>,

    pub opened_playlist_id: Option<String>,
    pub opened_playlist_uri: Option<String>,
    pub opened_playlist_name: Option<String>,

    pub search_active: bool,
    pub search_query: String,
}

impl BrowserState {
    pub fn new() -> Self {
        let mut pls = ListState::default();
        pls.select(Some(0));

        let mut tr = ListState::default();
        tr.select(Some(0));

        Self {
            focus: BrowserFocus::Playlists,
            playlists: vec![],
            playlists_state: pls,
            playlists_offset: 0,
            playlists_next: None,
            tracks: vec![],
            tracks_state: tr,
            tracks_offset: 0,
            tracks_next: None,
            opened_playlist_id: None,
            opened_playlist_uri: None,
            opened_playlist_name: None,
            search_active: false,
            search_query: String::new(),
        }
    }

    fn selected_playlist_index(&self) -> Option<usize> {
        self.playlists_state.selected()
    }

    fn selected_track_index(&self) -> Option<usize> {
        self.tracks_state.selected()
    }

    pub fn filtered_track_indices(&self) -> Vec<usize> {
        use fuzzy_matcher::FuzzyMatcher;
        use fuzzy_matcher::skim::SkimMatcherV2;

        if self.search_query.trim().is_empty() {
            return (0..self.tracks.len()).collect();
        }

        let q = self.search_query.trim();
        let matcher = SkimMatcherV2::default();

        let mut scored: Vec<(i64, usize)> = self
            .tracks
            .iter()
            .enumerate()
            .filter_map(|(i, t)| {
                let hay = format!("{} {}", t.artist, t.name);
                matcher.fuzzy_match(&hay, q).map(|score| (score, i))
            })
            .collect();

        scored.sort_by(|a, b| b.0.cmp(&a.0));

        scored.into_iter().map(|(_, i)| i).collect()
    }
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
}

impl App {
    pub fn new() -> Result<Self> {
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
            last_fetch: Instant::now() - Duration::from_secs(10),
            last_tick: Instant::now(),
            progress_anchor_ms: 0,
            progress_anchor_instant: Instant::now(),
        })
    }

    // ================= Core =================

    pub fn tick(&mut self) {
        self.last_tick = Instant::now();

        // clears status if time is expired
        if let Some(until) = self.status_until {
            if Instant::now() >= until {
                self.status = "Ready".to_string();
                self.status_until = None;
            }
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
            Err(e) => self.set_status(format!("Error: {e}"), Duration::from_secs(5)),
        }

        // playback
        match self.spotify.playback_state() {
            Ok(st) => self.playback = st,
            Err(e) => self.set_status(format!("Playback Error: {e}"), Duration::from_secs(5)),
        }
    }

    pub fn force_refresh(&mut self) {
        match self.spotify.force_refresh() {
            Ok(_) => self.status = "Refreshed token".into(),
            Err(e) => self.set_status(format!("Refresh failed: {e}"), Duration::from_secs(5)),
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
                    Duration::from_secs(2),
                );
                self.fetch_now_playing();
            }
            Err(e) => self.set_status(format!("Shuffle Error: {e}"), Duration::from_secs(5)),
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
                self.set_status(format!("Repeat: {label}"), Duration::from_secs(2));
                self.fetch_now_playing();
            }
            Err(e) => self.set_status(format!("Repeat Error: {e}"), Duration::from_secs(5)),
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
            Err(e) => self.set_status(format!("Control Error: {e}"), Duration::from_secs(5)),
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

    // ================= Browser =================

    pub fn toggle_browser(&mut self) {
        match self.view {
            View::NowPlaying => {
                self.view = View::Browser;
                self.status = "Browser".into();
                if cover::is_kitty() {
                    let _ = cover::kitty_clear();
                }
                if self.browser.playlists.is_empty() {
                    self.load_playlists();
                }
            }
            View::Browser => {
                self.view = View::NowPlaying;
                self.status = "Now Playing".into();
                self.sync_cover_from_now();
                self.cover_dirty = true;
            }
        }
    }

    pub fn browser_back(&mut self) {
        if self.view == View::Browser {
            self.toggle_browser();
        }
    }

    pub fn browser_switch_focus(&mut self) {
        self.browser.focus = match self.browser.focus {
            BrowserFocus::Playlists => BrowserFocus::Tracks,
            BrowserFocus::Tracks => BrowserFocus::Playlists,
        };
    }

    pub fn browser_move_down(&mut self) {
        match self.browser.focus {
            BrowserFocus::Playlists => self.move_playlist_down(),
            BrowserFocus::Tracks => self.move_track_down(),
        }
    }

    pub fn browser_move_up(&mut self) {
        match self.browser.focus {
            BrowserFocus::Playlists => self.move_playlist_up(),
            BrowserFocus::Tracks => self.move_track_up(),
        }
    }

    pub fn browser_enter(&mut self) {
        match self.browser.focus {
            BrowserFocus::Playlists => self.open_selected_playlist(),
            BrowserFocus::Tracks => self.play_selected_track(),
        }
    }

    // ================= Pagination =================

    fn load_playlists(&mut self) {
        if let Ok((pls, next)) = self.spotify.playlists_page(50, 0) {
            self.browser.playlists = pls;
            self.browser.playlists_next = next;
            self.browser.playlists_offset = 0;
            self.browser.playlists_state.select(Some(0));
        }
    }

    fn load_more_playlists(&mut self) {
        let Some(_) = self.browser.playlists_next else {
            return;
        };
        let offset = self.browser.playlists_offset + 50;

        if let Ok((mut more, next)) = self.spotify.playlists_page(50, offset) {
            self.browser.playlists.append(&mut more);
            self.browser.playlists_offset = offset;
            self.browser.playlists_next = next;
        }
    }

    fn load_tracks(&mut self, playlist_id: &str) {
        if let Ok((tracks, next)) = self.spotify.playlist_tracks_page(playlist_id, 50, 0) {
            self.browser.tracks = tracks;
            self.browser.tracks_next = next;
            self.browser.tracks_offset = 0;
            self.browser.tracks_state.select(Some(0));
        }
    }

    fn load_more_tracks(&mut self, playlist_id: &str) {
        let Some(_) = self.browser.tracks_next else {
            return;
        };
        let offset = self.browser.tracks_offset + 50;

        if let Ok((mut more, next)) = self.spotify.playlist_tracks_page(playlist_id, 50, offset) {
            self.browser.tracks.append(&mut more);
            self.browser.tracks_offset = offset;
            self.browser.tracks_next = next;
        }
    }

    // ================= Selection helpers =================

    fn move_playlist_down(&mut self) {
        let i = self.browser.playlists_state.selected().unwrap_or(0);
        if i + 1 >= self.browser.playlists.len() {
            self.load_more_playlists();
        }
        let max = self.browser.playlists.len().saturating_sub(1);
        self.browser.playlists_state.select(Some((i + 1).min(max)));
    }

    fn move_playlist_up(&mut self) {
        let i = self.browser.playlists_state.selected().unwrap_or(0);
        self.browser
            .playlists_state
            .select(Some(i.saturating_sub(1)));
    }

    fn move_track_down(&mut self) {
        let i = self.browser.tracks_state.selected().unwrap_or(0);
        if i + 1 >= self.browser.tracks.len() {
            if let Some(id) = &self.browser.opened_playlist_id.clone() {
                self.load_more_tracks(&id);
            }
        }
        let max = self.browser.tracks.len().saturating_sub(1);
        self.browser.tracks_state.select(Some((i + 1).min(max)));
    }

    fn move_track_up(&mut self) {
        let i = self.browser.tracks_state.selected().unwrap_or(0);
        self.browser.tracks_state.select(Some(i.saturating_sub(1)));
    }

    fn open_selected_playlist(&mut self) {
        let Some(i) = self.browser.selected_playlist_index() else {
            return;
        };
        let Some(pl) = self.browser.playlists.get(i) else {
            return;
        };

        let pl_id = pl.id.clone();
        let pl_uri = pl.uri.clone();
        let pl_name = pl.name.clone();

        self.browser.opened_playlist_id = Some(pl_id.clone());
        self.browser.opened_playlist_uri = Some(pl_uri);
        self.browser.opened_playlist_name = Some(pl_name);

        self.browser.focus = BrowserFocus::Tracks;

        self.load_tracks_all(&pl_id);
    }

    fn load_tracks_all(&mut self, playlist_id: &str) {
        match self.spotify.playlist_tracks_all(playlist_id) {
            Ok(tracks) => {
                self.browser.tracks = tracks;
                self.browser.tracks_state.select(Some(0));
                self.browser.tracks_next = None;
                self.browser.tracks_offset = 0;
            }
            Err(e) => self.set_status(format!("Tracks Error: {e}"), Duration::from_secs(5)),
        }
    }

    fn play_selected_track(&mut self) {
        let Some(uri) = &self.browser.opened_playlist_uri else {
            return;
        };

        let Some(selected) = self.browser.selected_track_index() else {
            return;
        };

        let idxs = self.browser.filtered_track_indices();

        let Some(i) = idxs.get(selected).copied() else {
            return;
        };

        let Some(t) = self.browser.tracks.get(i) else {
            return;
        };

        let Some(track_uri) = t.uri.as_deref() else {
            return;
        };

        let _ = self.spotify.play_from_playlist(uri, Some(track_uri));
        self.fetch_now_playing();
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

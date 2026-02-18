use anyhow::Result;
use ratatui::widgets::ListState;
use std::thread;

use crate::app::{STATUS_TTL_ERROR, STATUS_TTL_INFO};
use crate::spotify::{Playlist, PlaylistTrack, SpotifyClient};

use super::{App, View};

const PLAYLIST_PAGE_LIMIT: u32 = 50;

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

    pub filter_dirty: bool,
    pub filtered_cache: Vec<usize>,
    last_filter_query: String,
    tracks_version: u64,
    cached_tracks_version: u64,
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
            filter_dirty: true,
            filtered_cache: Vec::new(),
            last_filter_query: String::new(),
            tracks_version: 0,
            cached_tracks_version: 0,
        }
    }

    fn selected_playlist_index(&self) -> Option<usize> {
        self.playlists_state.selected()
    }

    fn selected_track_index(&self) -> Option<usize> {
        self.tracks_state.selected()
    }

    pub fn mark_tracks_changed(&mut self) {
        self.tracks_version = self.tracks_version.wrapping_add(1);
        self.filter_dirty = true;
    }

    pub fn mark_query_changed(&mut self) {
        self.filter_dirty = true;
    }

    pub fn update_filter_cache(&mut self) {
        if !self.filter_dirty
            && self.last_filter_query == self.search_query
            && self.cached_tracks_version == self.tracks_version
        {
            return;
        }

        self.last_filter_query = self.search_query.clone();
        self.cached_tracks_version = self.tracks_version;
        self.filter_dirty = false;

        self.filtered_cache.clear();

        if self.search_query.trim().is_empty() {
            self.filtered_cache.extend(0..self.tracks.len());
            return;
        }

        use fuzzy_matcher::FuzzyMatcher;
        use fuzzy_matcher::skim::SkimMatcherV2;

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
        self.filtered_cache
            .extend(scored.into_iter().map(|(_, i)| i));
    }
}

// Messages from the background thread back to the UI thread.
pub enum BgMsg {
    TracksLoaded {
        playlist_id: String,
        tracks: Vec<PlaylistTrack>,
    },
    TracksFailed {
        playlist_id: String,
        err: String,
    },
}

impl App {
    // ================= Browser =================

    pub fn toggle_browser(&mut self) {
        match self.view {
            View::NowPlaying => {
                self.view = View::Browser;
                self.status = "Browser".into();

                if crate::ui::cover::is_kitty() {
                    let _ = crate::ui::cover::kitty_clear();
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

    // ================= Background handling =================

    pub(crate) fn handle_bg_msg(&mut self, msg: BgMsg) {
        match msg {
            BgMsg::TracksLoaded {
                playlist_id,
                tracks,
            } => {
                self.tracks_cache
                    .insert(playlist_id.clone(), tracks.clone());

                // only apply to UI if this playlist is still the opened one
                if self.browser.opened_playlist_id.as_deref() == Some(&playlist_id) {
                    self.browser.tracks = tracks;
                    self.browser.tracks_state.select(Some(0));
                    self.browser.mark_tracks_changed();
                    self.browser.tracks_next = None;
                    self.browser.tracks_offset = 0;
                    self.loading_playlist_id = None;
                    self.set_status("Tracks loaded".to_string(), STATUS_TTL_INFO);
                }
            }

            BgMsg::TracksFailed { playlist_id, err } => {
                if self.browser.opened_playlist_id.as_deref() == Some(&playlist_id) {
                    self.loading_playlist_id = None;
                }
                self.set_status(format!("Tracks Error: {err}"), STATUS_TTL_ERROR);
            }
        }
    }

    // ================= Pagination =================

    fn load_playlists(&mut self) {
        if let Ok((pls, next)) = self.spotify.playlists_page(PLAYLIST_PAGE_LIMIT, 0) {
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
        let offset = self.browser.playlists_offset + PLAYLIST_PAGE_LIMIT;

        if let Ok((mut more, next)) = self.spotify.playlists_page(PLAYLIST_PAGE_LIMIT, offset) {
            self.browser.playlists.append(&mut more);
            self.browser.playlists_offset = offset;
            self.browser.playlists_next = next;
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

        self.open_tracks_cached_or_load(&pl_id);
    }

    fn open_tracks_cached_or_load(&mut self, playlist_id: &str) {
        if let Some(cached) = self.tracks_cache.get(playlist_id).cloned() {
            self.browser.tracks = cached;
            self.browser.tracks_state.select(Some(0));
            self.browser.mark_tracks_changed();
            self.browser.tracks_next = None;
            self.browser.tracks_offset = 0;
            self.loading_playlist_id = None;
            return;
        }

        self.browser.tracks.clear();
        self.browser.mark_tracks_changed();
        self.browser.tracks_state.select(Some(0));
        self.browser.tracks_next = None;
        self.browser.tracks_offset = 0;

        self.loading_playlist_id = Some(playlist_id.to_string());

        let tx = self.bg_tx.clone();
        let playlist_id = playlist_id.to_string();

        thread::spawn(move || {
            let res = (|| -> Result<Vec<PlaylistTrack>> {
                let mut sp = SpotifyClient::for_bg()?;
                sp.playlist_tracks_all(&playlist_id)
            })();

            match res {
                Ok(tracks) => {
                    let _ = tx.send(BgMsg::TracksLoaded {
                        playlist_id,
                        tracks,
                    });
                }
                Err(e) => {
                    let _ = tx.send(BgMsg::TracksFailed {
                        playlist_id,
                        err: e.to_string(),
                    });
                }
            }
        });
    }

    fn play_selected_track(&mut self) {
        let Some(uri) = self.browser.opened_playlist_uri.clone() else {
            return;
        };
        let Some(selected) = self.browser.selected_track_index() else {
            return;
        };

        self.browser.update_filter_cache();
        let idxs = &self.browser.filtered_cache;

        let Some(i) = idxs.get(selected).copied() else {
            return;
        };

        let Some(t) = self.browser.tracks.get(i) else {
            return;
        };
        let Some(track_uri) = t.uri.as_deref() else {
            return;
        };

        let _ = self.spotify.play_from_playlist(&uri, Some(track_uri));

        self.fetch_now_playing();
    }
}

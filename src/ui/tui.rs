use anyhow::Result;
use std::{io, time::Duration};

use crossterm::{
    event::{self, Event, KeyCode, KeyEventKind},
    execute,
    terminal::{EnterAlternateScreen, LeaveAlternateScreen, disable_raw_mode, enable_raw_mode},
};

use ratatui::{
    Terminal,
    backend::CrosstermBackend,
    layout::{Alignment, Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Borders, List, ListItem, Paragraph},
};

use crate::app::{App, BrowserFocus, View};
use crate::spotify::RepeatState;
use crate::ui::cover;

const ACCENT: Color = Color::Rgb(168, 138, 255); // Purple
const FG: Color = Color::White;
const DIM: Color = Color::DarkGray;

// Terminal cell aspect ratio
const CELL_ASPECT: f32 = 2.0;

const UI_TICK: Duration = Duration::from_millis(4);
const FETCH_INTERVAL: Duration = Duration::from_millis(800);

pub fn run() -> Result<()> {
    let mut app = App::new()?;

    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    res
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>, app: &mut App) -> Result<()> {
    // For kitty icat
    let mut last_cover_area: Option<Rect> = None;

    loop {
        while event::poll(Duration::from_millis(0))? {
            match event::read()? {
                Event::Key(key)
                    if key.kind == KeyEventKind::Press || key.kind == KeyEventKind::Repeat =>
                {
                    match key.code {
                        KeyCode::Char('q') => return Ok(()),

                        // Global-ish
                        KeyCode::Char('b') => app.toggle_browser(),

                        // NowPlaying keys
                        KeyCode::Char('R') if app.view == View::NowPlaying => app.force_refresh(),
                        KeyCode::Char(' ') if app.view == View::NowPlaying => {
                            app.toggle_play_pause()
                        }
                        KeyCode::Char('s') if app.view == View::NowPlaying => app.toggle_shuffle(),
                        KeyCode::Char('r') if app.view == View::NowPlaying => app.cycle_repeat(),
                        KeyCode::Char('n') if app.view == View::NowPlaying => app.next_track(),
                        KeyCode::Char('p') if app.view == View::NowPlaying => app.prev_track(),

                        // Browser: search mode
                        KeyCode::Char('/')
                            if app.view == View::Browser
                                && app.browser.focus == BrowserFocus::Tracks =>
                        {
                            app.browser.search_active = true;
                            app.browser.search_query.clear();
                            app.browser.mark_query_changed();
                        }
                        KeyCode::Esc if app.view == View::Browser && app.browser.search_active => {
                            app.browser.search_active = false;
                        }
                        KeyCode::Backspace
                            if app.view == View::Browser && app.browser.search_active =>
                        {
                            app.browser.search_query.pop();
                            app.browser.mark_query_changed();
                        }
                        KeyCode::Char(c)
                            if app.view == View::Browser
                                && app.browser.focus == BrowserFocus::Tracks
                                && app.browser.search_active =>
                        {
                            if !c.is_control() {
                                app.browser.search_query.push(c);
                                app.browser.mark_query_changed();
                            }
                        }
                        KeyCode::Enter
                            if app.view == View::Browser && app.browser.search_active =>
                        {
                            app.browser.search_active = false;
                        }

                        // Browser keys
                        KeyCode::Esc if app.view == View::Browser => app.browser_back(),
                        KeyCode::Tab if app.view == View::Browser => app.browser_switch_focus(),
                        KeyCode::Down if app.view == View::Browser => app.browser_move_down(),
                        KeyCode::Up if app.view == View::Browser => app.browser_move_up(),
                        KeyCode::Enter if app.view == View::Browser => app.browser_enter(),

                        _ => {}
                    }
                }

                Event::Resize(_, _) => {
                    if cover::is_kitty() && app.view == View::NowPlaying {
                        app.cover_dirty = true;
                    }
                }

                _ => {}
            }
        }

        // update after input to fix delay
        app.tick();
        app.maybe_fetch(FETCH_INTERVAL);

        if app.view == View::Browser {
            app.browser.update_filter_cache();
        }

        terminal.draw(|f| {
            let size = f.size();

            match app.view {
                View::NowPlaying => {
                    // ===== Layout: 3 blocks =====
                    let chunks = Layout::default()
                        .direction(Direction::Vertical)
                        .margin(1)
                        .constraints([
                            Constraint::Length(3), // status
                            Constraint::Min(12),   // cover
                            Constraint::Length(7), // track + time
                        ])
                        .split(size);

                    // ===== Status / Header =====
                    let (shuffle_on, repeat_state) = match &app.playback {
                        Some(p) => (p.shuffle, Some(p.repeat)),
                        None => (false, None),
                    };

                    let shuffle_style = if shuffle_on {
                        Style::default().fg(ACCENT).add_modifier(Modifier::BOLD)
                    } else {
                        Style::default().fg(DIM)
                    };

                    let (repeat_glyph, repeat_style) = match repeat_state {
                        Some(RepeatState::Context) => (
                            glyph_repeat(),
                            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                        ),
                        Some(RepeatState::Track) => (
                            glyph_repeat_one(),
                            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                        ),
                        _ => (glyph_repeat(), Style::default().fg(DIM)), // Off oder unknown
                    };

                    let header_line = Line::from(vec![
                        Span::styled(
                            "vnic03", // TODO: Allow user to config
                            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                        ),
                        Span::raw("  "),
                        Span::styled(
                            format!("• {}", app.status),
                            Style::default().fg(DIM).add_modifier(Modifier::ITALIC),
                        ),
                        Span::raw("  "),
                        Span::styled("• ", Style::default().fg(DIM)),
                        Span::styled(glyph_shuffle(), shuffle_style),
                        Span::raw(" "),
                        Span::styled(repeat_glyph, repeat_style),
                    ]);

                    let header = Paragraph::new(header_line)
                        .alignment(Alignment::Center)
                        .block(
                            Block::default()
                                .borders(Borders::ALL)
                                .border_type(BorderType::Rounded),
                        );
                    f.render_widget(header, chunks[0]);

                    // ===== Cover =====
                    let cover_cols = Layout::default()
                        .direction(Direction::Horizontal)
                        .constraints([
                            Constraint::Min(0),
                            Constraint::Length(48),
                            Constraint::Min(0),
                        ])
                        .split(chunks[1]);

                    let cover_area = cover_cols[1];
                    last_cover_area = Some(cover_area);

                    let cover_block = Block::default()
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded)
                        .title(Line::from(vec![Span::styled(
                            " NOW PLAYING ",
                            Style::default().fg(DIM),
                        )]));
                    f.render_widget(cover_block, cover_area);

                    // ===== Track + Time =====
                    let combined = chunks[2];

                    let combined_block = Block::default()
                        .borders(Borders::ALL)
                        .border_type(BorderType::Rounded)
                        .title(Line::from(vec![Span::styled(
                            " TRACK ",
                            Style::default().fg(DIM),
                        )]));
                    let inner = combined_block.inner(combined);
                    f.render_widget(combined_block, combined);

                    let inner_rows = Layout::default()
                        .direction(Direction::Vertical)
                        .constraints([
                            Constraint::Length(5), // track text
                            Constraint::Length(1), // time
                        ])
                        .split(inner);

                    // --- Track text ---
                    let (track, artist, album) = if let Some(np) = &app.now {
                        (np.track.as_str(), np.artist.as_str(), np.album.as_str())
                    } else {
                        ("Nothing playing", "—", "—")
                    };

                    let track_lines = vec![
                        Line::from(vec![Span::styled(
                            track,
                            Style::default().fg(FG).add_modifier(Modifier::BOLD),
                        )]),
                        Line::from(vec![
                            Span::styled("by ", Style::default().fg(DIM)),
                            Span::styled(artist, Style::default().fg(FG)),
                            Span::styled(" on ", Style::default().fg(DIM)),
                            Span::styled(album, Style::default().fg(FG)),
                        ]),
                    ];

                    let track_text = Paragraph::new(track_lines).alignment(Alignment::Center);
                    f.render_widget(track_text, inner_rows[0]);

                    // --- time line ---
                    let label = if let Some(np) = &app.now {
                        let p = app.computed_progress_ms();
                        let d = np.duration_ms.max(1);
                        format!("{} / {}", fmt_ms(p), fmt_ms(d))
                    } else {
                        "0:00 / 0:00".to_string()
                    };

                    let time_line = Paragraph::new(Line::from(Span::styled(
                        label,
                        Style::default().fg(ACCENT),
                    )))
                    .alignment(Alignment::Center);
                    f.render_widget(time_line, inner_rows[1]);
                }

                View::Browser => {
                    // ===== Layout: header, main, footer =====
                    let chunks = Layout::default()
                        .direction(Direction::Vertical)
                        .margin(1)
                        .constraints([
                            Constraint::Length(3),
                            Constraint::Min(10),
                            Constraint::Length(3),
                        ])
                        .split(size);

                    // Header
                    let title = match app.browser.opened_playlist_name.as_deref() {
                        Some(name) => format!("BROWSER — {}", name),
                        None => "BROWSER".to_string(),
                    };

                    let header_line = Line::from(vec![
                        Span::styled(
                            title,
                            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                        ),
                        Span::raw("  "),
                        Span::styled(format!("• {}", app.status), Style::default().fg(DIM)),
                        Span::raw("  "),
                        Span::styled(
                            "[Esc] back  [Tab] switch  [Enter] open/play",
                            Style::default().fg(DIM),
                        ),
                    ]);

                    let header = Paragraph::new(header_line)
                        .alignment(Alignment::Center)
                        .block(
                            Block::default()
                                .borders(Borders::ALL)
                                .border_type(BorderType::Rounded),
                        );
                    f.render_widget(header, chunks[0]);

                    // Main: two panels
                    let cols = Layout::default()
                        .direction(Direction::Horizontal)
                        .constraints([Constraint::Percentage(35), Constraint::Percentage(65)])
                        .split(chunks[1]);

                    // Left: playlists
                    let left_title = match app.browser.focus {
                        BrowserFocus::Playlists => Span::styled(
                            " PLAYLISTS ",
                            Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                        ),
                        _ => Span::styled(" PLAYLISTS ", Style::default().fg(DIM)),
                    };

                    let playlist_items = app
                        .browser
                        .playlists
                        .iter()
                        .map(|p| {
                            let line = format!("{}  ({})", p.name, p.tracks_total);
                            ListItem::new(line)
                        })
                        .collect::<Vec<_>>();

                    let playlists = List::new(playlist_items)
                        .block(
                            Block::default()
                                .borders(Borders::ALL)
                                .border_type(BorderType::Rounded)
                                .title(Line::from(left_title)),
                        )
                        .highlight_symbol("➜ ")
                        .highlight_style(Style::default().fg(FG).add_modifier(Modifier::BOLD));

                    f.render_stateful_widget(playlists, cols[0], &mut app.browser.playlists_state);

                    // Right: tracks + search
                    let right_title =
                        if app.browser.search_active || !app.browser.search_query.is_empty() {
                            Span::styled(
                                format!(" TRACKS  /{} ", app.browser.search_query),
                                Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                            )
                        } else {
                            match app.browser.focus {
                                BrowserFocus::Tracks => Span::styled(
                                    " TRACKS ",
                                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                                ),
                                _ => Span::styled(" TRACKS ", Style::default().fg(DIM)),
                            }
                        };

                    let track_items = app
                        .browser
                        .filtered_cache
                        .iter()
                        .map(|&i| {
                            let t = &app.browser.tracks[i];
                            let playable = t.uri.is_some();
                            let prefix = if playable { " " } else { "×" };
                            let line = format!("{prefix} {} — {}", t.artist, t.name);
                            ListItem::new(line)
                        })
                        .collect::<Vec<_>>();

                    let tracks = List::new(track_items)
                        .block(
                            Block::default()
                                .borders(Borders::ALL)
                                .border_type(BorderType::Rounded)
                                .title(Line::from(right_title)),
                        )
                        .highlight_symbol("➜ ")
                        .highlight_style(Style::default().fg(FG).add_modifier(Modifier::BOLD));

                    f.render_stateful_widget(tracks, cols[1], &mut app.browser.tracks_state);

                    // Footer: mini now playing
                    let footer_text = if let Some(np) = &app.now {
                        format!("Playing: {} — {}  ({})", np.artist, np.track, np.album)
                    } else {
                        "Playing: —".to_string()
                    };

                    let footer =
                        Paragraph::new(Span::styled(footer_text, Style::default().fg(DIM)))
                            .alignment(Alignment::Center)
                            .block(
                                Block::default()
                                    .borders(Borders::ALL)
                                    .border_type(BorderType::Rounded),
                            );

                    f.render_widget(footer, chunks[2]);
                }
            }
        })?;

        // ===== Kitty cover render =====
        if app.view == View::NowPlaying && cover::is_kitty() && app.cover_dirty {
            app.cover_dirty = false;
            let _ = cover::kitty_clear();

            if let (Some(path), Some(area)) = (app.cover_file.as_deref(), last_cover_area) {
                let inner_x = area.x + 1;
                let inner_y = area.y + 1;
                let inner_w = area.width.saturating_sub(2);
                let inner_h = area.height.saturating_sub(2);

                if inner_w > 0 && inner_h > 0 {
                    let max_w = (inner_h as f32 * CELL_ASPECT).floor() as u16;
                    let w = inner_w.min(max_w).max(1);
                    let h = ((w as f32 / CELL_ASPECT).floor() as u16)
                        .min(inner_h)
                        .max(1);

                    let x = inner_x + (inner_w - w) / 2;
                    let y = inner_y + (inner_h - h) / 2;

                    let _ = cover::kitty_draw_cover(path, x, y, w, h);
                }
            }
        }

        // tiny sleep so it doesn't burn a core
        std::thread::sleep(UI_TICK);
    }
}

fn fmt_ms(ms: u64) -> String {
    let total = ms / 1000;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

fn glyph_shuffle() -> &'static str {
    "󰒟"
}

fn glyph_repeat() -> &'static str {
    "󰑖"
}

fn glyph_repeat_one() -> &'static str {
    "󰑘"
}

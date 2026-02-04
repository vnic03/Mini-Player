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
    widgets::{Block, BorderType, Borders, Paragraph},
};

use crate::app::App;
use crate::ui::cover;

const ACCENT: Color = Color::Rgb(168, 138, 255);
const FG: Color = Color::White;
const DIM: Color = Color::DarkGray;

// Terminal cell aspect ratio
const CELL_ASPECT: f32 = 2.0;

const UI_TICK: Duration = Duration::from_millis(100);
const FETCH_INTERVAL: Duration = Duration::from_millis(1200);

pub fn run() -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen)?;

    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let res = run_app(&mut terminal);

    disable_raw_mode()?;
    execute!(terminal.backend_mut(), LeaveAlternateScreen)?;
    terminal.show_cursor()?;

    res
}

fn run_app(terminal: &mut Terminal<CrosstermBackend<io::Stdout>>) -> Result<()> {
    let mut app = App::new()?;

    // For kitty icat
    let mut last_cover_area: Option<Rect> = None;

    loop {
        app.tick();
        app.maybe_fetch(FETCH_INTERVAL);

        terminal.draw(|f| {
            let size = f.size();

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
            let header_line = Line::from(vec![
                Span::styled(
                    "Luna",
                    Style::default().fg(ACCENT).add_modifier(Modifier::BOLD),
                ),
                Span::styled("  v-nic03", Style::default().fg(FG)),
                Span::raw("  "),
                Span::styled(
                    format!("• {}", app.status),
                    Style::default().fg(DIM).add_modifier(Modifier::ITALIC),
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

            let time_line =
                Paragraph::new(Line::from(Span::styled(label, Style::default().fg(ACCENT))))
                    .alignment(Alignment::Center);
            f.render_widget(time_line, inner_rows[1]);
        })?;

        // ===== Kitty cover render =====
        if cover::is_kitty() && app.cover_dirty {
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

        // ===== Input =====
        if event::poll(UI_TICK)? {
            match event::read()? {
                Event::Key(key) if key.kind == KeyEventKind::Press => match key.code {
                    KeyCode::Char('q') => break,
                    KeyCode::Char('r') => app.force_refresh(),
                    KeyCode::Char(' ') => app.toggle_play_pause(),
                    KeyCode::Char('n') => app.next_track(),
                    KeyCode::Char('p') => app.prev_track(),
                    _ => {}
                },
                Event::Resize(_, _) => {
                    if cover::is_kitty() {
                        app.cover_dirty = true;
                    }
                }
                _ => {}
            }
        }
    }

    Ok(())
}

fn fmt_ms(ms: u64) -> String {
    let total = ms / 1000;
    let m = total / 60;
    let s = total % 60;
    format!("{m}:{s:02}")
}

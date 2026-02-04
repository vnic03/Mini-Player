use anyhow::Result;

mod app;
mod cache;
mod config;
mod spotify;
mod ui;

fn main() -> Result<()> {
    ui::tui::run()
}

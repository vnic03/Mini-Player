use anyhow::{Result, anyhow};
use std::{path::PathBuf, process::Command};

pub fn cover_path() -> PathBuf {
    std::env::temp_dir().join("spotify-widget-cover.jpg")
}

pub fn is_kitty() -> bool {
    std::env::var("KITTY_WINDOW_ID").is_ok()
}

pub fn download_cover(url: &str) -> Result<PathBuf> {
    let resp = reqwest::blocking::get(url)?.error_for_status()?;
    let bytes = resp.bytes()?;
    let path = cover_path();
    std::fs::write(&path, &bytes)?;
    Ok(path)
}

/// Render in current kitty terminal using the `kitten` binary
pub fn kitty_draw_cover(path: &std::path::Path, x: u16, y: u16, w: u16, h: u16) -> Result<()> {
    if w == 0 || h == 0 {
        return Ok(());
    }
    let place = format!("{w}x{h}@{x}x{y}");

    let status = Command::new("kitten")
        .args([
            "icat",
            "--transfer-mode",
            "stream",
            "--place",
            &place,
            path.to_string_lossy().as_ref(),
        ])
        .status()
        .map_err(|e| anyhow!("failed to run `kitten icat`: {e}"))?;

    if !status.success() {
        return Err(anyhow!("`kitten icat` exited with status: {status}"));
    }
    Ok(())
}

pub fn kitty_clear() -> Result<()> {
    let status = Command::new("kitten")
        .args(["icat", "--clear"])
        .status()
        .map_err(|e| anyhow!("failed to run `kitten icat --clear`: {e}"))?;

    if !status.success() {
        return Err(anyhow!(
            "`kitten icat --clear` exited with status: {status}"
        ));
    }
    Ok(())
}

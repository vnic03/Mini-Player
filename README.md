# Mini Player

![Rust](https://img.shields.io/badge/Rust-1.93.0-000000?logo=rust&logoColor=white)
![Edition](https://img.shields.io/badge/Edition-2024-orange)
![License](https://img.shields.io/badge/License-MIT-green)
![Status](https://img.shields.io/badge/Status-Active-success)

A terminal-based Spotify mini player built in Rust.

Mini Player provides a lightweight TUI for controlling Spotify playback and browsing your music without opening the full Spotify desktop app.

![Mini Player Screenshot](assets/example.png)
> **Note:** Parts of the visual appearance are influenced by the active Kitty terminal theme

## Features

- Terminal-based Spotify mini player (TUI)
- Spotify OAuth login flow (PKCE)
- Playback controls (play/pause, next/previous, etc.)
- Playlist browsing

## Controls / Key Bindings

### Global
- `q` — Quit the application
- `b` — Toggle playlist/browser view

### Now Playing View
- `Space` — Play / Pause
- `n` — Next track
- `p` — Previous track
- `s` — Toggle shuffle
- `r` — Cycle repeat mode
- `R` — Force refresh

### Browser View
- `Tab` — Switch focus (e.g. playlists / tracks)
- `Up` / `Down` — Navigate list
- `Enter` — Open / Select / Play (depending on focused item)
- `Esc` — Go back

### Browser Search (Tracks)
- `/` — Start search mode (when track list is focused)
- Type text — Update search query
- `Backspace` — Delete last character
- `Enter` — Confirm / exit search mode
- `Esc` — Cancel search mode

## Requirements

- A Spotify account
- A Spotify Developer app (`client_id`)
- A [Kitty](https://sw.kovidgoyal.net/kitty/) terminal

## Installation (Prebuilt Binary)

Download the latest release from the **Releases** page and extract it.

### Linux (x86_64 / AMD64)

```bash
tar -xzf mini-player-linux-x86_64.tar.gz
chmod +x mini-player
./mini-player
```

## Setup

### 1) Create a Spotify app

Create an app in the Spotify Developer Dashboard and copy your Client ID.

### 2) Add Redirect URI in Spotify Dashboard

Make sure your Spotify app has this redirect URI configured:

```
http://127.0.0.1:8888/callback
```

### 3) Start the app

Run ./mini-player and paste your client_id when prompted (only needed the first time).

## Releases

Prebuilt binaries are published in GitHub Releases.

## ❤️ Support

If you like this project and want to support further development, consider sponsoring:

[![Sponsor on GitHub](https://img.shields.io/badge/Sponsor-GitHub-lightgrey?logo=github)](https://github.com/sponsors/vnic03)
[![PayPal](https://img.shields.io/badge/Donate-PayPal-blue?logo=paypal)](https://paypal.me/iNico2405)

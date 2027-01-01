# Lokal Music

A lightweight local music player for Linux, built with Tauri, Rust, Svelte, and Tailwind CSS.

Lokal Music scans a local music folder, reads embedded metadata and cover art, and plays your library natively with no cloud account. Lyrics can optionally be fetched from LRCLIB, and genre/year tags can optionally be filled from the Deezer catalog.

## Features

- Scans MP3, FLAC, OGG, M4A, and WAV files with embedded tags and cover art, plus cover.jpg/folder.jpg folder artwork fallback
- Asynchronous, cancellable library scans with live progress and incremental mtime/size diffing (only changed files are re-read)
- Optional refresh-on-startup and music-folder watch mode for automatic library updates
- Library views for Tracks, Artists, Albums, and Favorites, plus live search
- Sortable track lists by title, artist, album, year, duration, date added, play count, or last played
- Play history with play counts and Recently Added, Recently Played, and Most Played views (a play is counted after half the track, or 4 minutes, has been listened to)
- Browse by genre and decade with sidebar sections and filter chips; search shorthand like `90s rock`, `2020 electronic`, or `1975`
- Playlists: create, rename, delete, reorder, and add or remove tracks
- Play / shuffle albums and track lists, with shuffle and repeat (Off / All / One)
- Queue panel with reorder, remove, and clear
- Metadata editor with multi-track editing, genre chips and suggestions, live file details, catalog lookup, and validation
- Gapless playback and configurable crossfade (1–12 seconds)
- ReplayGain volume normalization (Off / Track / Album) with library-wide analysis and tagging
- Automatic library genre & year fill with preview, confidence matching, and optional overwrite
- 10-band equalizer with presets and automatic headroom
- Audio output device selection
- Sleep timer with presets, custom duration, and fade-out
- Synced and plain lyrics (.lrc), lyrics panel and theater mode with album-art-matched background colors, optional auto-fetch and library fetch from LRCLIB
- Visualizer, mini player, desktop media controls (MPRIS), and a system tray icon with playback controls and minimize-to-tray
- Playback session restore (queue, track, position, shuffle/repeat)
- Light, dark, and system themes with custom accent colors
- One-click per-user desktop install/uninstall on Linux (app menu entry and icons)

## Tech Stack

- **Shell:** Tauri v2
- **Backend:** Rust (`lofty`, `walkdir`, `rodio`, `symphonia`, `souvlaki`, `reqwest`)
- **Frontend:** SvelteKit + TypeScript + Tailwind CSS
- **Icons:** lucide-svelte

## Dependencies

### Arch Linux

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 curl wget file \
  alsa-lib dbus librsvg libappindicator patchelf nodejs npm
```

### Debian / Ubuntu

```bash
sudo apt update
sudo apt install -y \
  build-essential \
  pkg-config \
  curl \
  wget \
  file \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  libasound2-dev \
  libdbus-1-dev \
  patchelf \
  nodejs \
  npm
```

### Rust (all distros)

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
source "$HOME/.cargo/env"
```

## Development

```bash
git clone https://github.com/imbadwithnamestoo/lokal
cd lokal
npm install
npm run tauri dev
```

## Build

```bash
npm run tauri build
```

Outputs:

- `src-tauri/target/release/lokalmusic`
- `src-tauri/target/release/bundle/`

## Running the release binary

```bash
./src-tauri/target/release/lokalmusic
```

## Desktop Install

A release build can install itself from **Settings → Desktop** on Linux, without sudo. It copies the app to `~/.local/bin/lokalmusic` (or `$XDG_BIN_HOME`), adds `~/.local/share/applications/lokalmusic.desktop`, and installs icons under `~/.local/share/icons/hicolor/`.

Uninstalling removes the app, menu entry, and icons, and can optionally delete app data.

## Settings

- **Library:** music folder (type a path or browse), rescan with progress/cancel, refresh-on-startup and watch-folder options
- **Appearance:** theme and accent color
- **Playback:** gapless, crossfade, normalization, equalizer, output device
- **Lyrics:** auto-fetch and library-wide lyrics fetch
- **Storage:** storage usage, clear cache, reset app data
- **Desktop:** install/uninstall
- **Shortcuts:** shortcut reference

The default music folder is `$HOME/Music`.

## Data Locations

Lokal Music follows the XDG base directory layout on Linux (`XDG_CONFIG_HOME`, `XDG_DATA_HOME`, and `XDG_CACHE_HOME` are respected):

```text
~/.config/com.imbad.lokalmusic/
└── config.json     # music folder, playback, appearance, and lyric preferences

~/.local/share/com.imbad.lokalmusic/
├── playlists.json  # user playlists
├── history.json    # play counts and last-played timestamps per track
└── session.json    # last playback queue and position

~/.cache/com.imbad.lokalmusic/
├── tracks.json     # cached scanned library (with file mtime/size for incremental scans)
└── covers/         # extracted or folder album art (.jpg, .png, .webp, ...)
```

On first launch, Lokal Music moves any existing `config.json`, `playlists.json`, and `session.json` from the old cache directory into the new locations.

Fetched lyrics are saved as `.lrc` files next to the audio files. **Clear cache** removes only the rebuildable library index and covers. **Reset app data** deletes settings, playlists, play history, session, and cache, then closes Lokal Music; music and lyric files are left untouched.

## Keyboard Shortcuts

| Key | Action |
| :--- | :--- |
| `Space` | Play / Pause |
| `←` / `→` | Seek -5s / +5s |
| `Ctrl + ←` / `Ctrl + →` | Previous / Next track |
| `Ctrl + A` | Select all tracks in the current view |
| `M` | Toggle mini player |
| `Ctrl/⌘ + Click` | Toggle a track in the selection |
| `Shift + Click` | Select a range of tracks |
| `Esc` | Close menu/dialog, clear selection, exit theater or mini player |

## License

MIT

# Lokal

A lightweight local music player for Linux, built with Tauri, Rust, Svelte, and Tailwind CSS.

Lokal scans your local music folder, reads embedded metadata and cover art, and plays your library natively without any cloud or account.

## Features

- Local library scanning (MP3, FLAC, OGG, M4A, WAV)
- Embedded metadata and album art extraction
- Persistent library cache for fast startup
- Library, Artists, Albums, and Tracks views
- Real-time search across tracks, artists, and albums
- Queue panel with reorder, remove, and clear
- Play / Shuffle for albums and track lists
- Shuffle and Repeat (Off / All / One)
- Native audio playback with instant seeking
- Editable music folder path
- Favorites for albums

## Tech Stack

- **Shell:** Tauri v2
- **Backend:** Rust (`lofty`, `walkdir`, `rodio`, `symphonia`)
- **Frontend:** SvelteKit + TypeScript + Tailwind CSS
- **Icons:** lucide-svelte

## Dependencies

### Arch Linux

```bash
sudo pacman -S --needed base-devel webkit2gtk-4.1 curl wget file openssl \
  librsvg cmake clang nodejs npm
```

### Debian / Ubuntu

```bash
sudo apt update
sudo apt install -y \
  build-essential \
  curl \
  wget \
  file \
  libssl-dev \
  libwebkit2gtk-4.1-dev \
  libayatana-appindicator3-dev \
  librsvg2-dev \
  patchelf \
  cmake \
  clang \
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
git clone https://github.com/your-username/lokal.git
cd lokal
npm install
npm run tauri dev
```

## Build

```bash
npm run tauri build
```

Outputs:

- `src-tauri/target/release/lokal`
- `src-tauri/target/release/bundle/`

## Running the release binary

```bash
./src-tauri/target/release/lokal
```

## Data Locations

Lokal stores its cache and settings under Tauri's app cache directory:

```text
~/.cache/com.imbad.lokal/
├── tracks.json     # cached scanned library
├── config.json     # saved music folder path
└── covers/         # extracted album art
```

The default music folder is `$HOME/Music`. You can change it from the path input in the top bar and press Enter to rescan.

## Keyboard Shortcuts

| Key | Action |
| :--- | :--- |
| `Space` | Play / Pause |
| `←` / `→` | Seek -5s / +5s |
| `Ctrl + ←` / `Ctrl + →` | Previous / Next track |
| `Esc` | Close menu / blur search |

## License

MIT
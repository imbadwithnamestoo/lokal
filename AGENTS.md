# Lokal

Linux desktop music player: Tauri v2 + Rust backend (`src-tauri/`) and SvelteKit 5 + TypeScript + Tailwind v4 frontend (`src/`), bundled as a static SPA.

## Commands

- `npm run tauri dev` — full app dev (starts Vite on port 1420, strict port; Tauri expects `http://localhost:1420`).
- `npm run check` — Svelte/TypeScript check (`svelte-kit sync` + `svelte-check`); there is no lint/formatter script.
- `npm run build` — frontend static build to `build/`; `npm run tauri build` does this automatically before bundling.
- `cd src-tauri && cargo test` — all Rust tests; `cargo test --lib <name>` for a focused test.
- Frontend has no unit/integration test suite; verification is `npm run check`.
- `npm run tauri build` artifacts: `src-tauri/target/release/lokal` and `src-tauri/target/release/bundle/`.

## Architecture / conventions

- Tauri commands live in `src-tauri/src/lib.rs` (playback in `player.rs`, scanning/cache in `library.rs`, metadata/loudness/watch in their own modules). **Every new command must also be added to `tauri::generate_handler![]`** or the frontend `invoke` will fail.
- Tauri command args are camelCase on the JS side for Rust snake_case parameters (e.g. Rust `for_path` → JS `{ forPath }`). Backend emits events such as `library:progress`, `lyrics:progress`, `mpris:next`, `mpris:prev`; listen with `@tauri-apps/api/event`.
- Frontend state uses Svelte 5 runes in `*.svelte.ts` modules (`libraryState`, `playerState`, `settingsState`, etc.) with `$state`; keep reactive logic in these modules rather than stores.
- Playback is orchestrated from the frontend (`src/lib/player.svelte.ts`, `PlayerBar.svelte`): it calls `play_track`, `preload_next`, `promote_preloaded`, `discard_preload`, `seek_audio`, `start_crossfade`. The Rust `player.rs` engine is a process-wide `OnceLock`; do not assume per-window/per-track instances.
- Audio formats/metadata use `lofty`; playback uses `rodio` + custom `symphonia_source.rs`; UI icons use `lucide-svelte`.
- SvelteKit runs only in SPA mode (`ssr = false`, `prerender = false` in `src/routes/+layout.ts`); avoid server-only SvelteKit APIs. `tauri.conf.json` uses `frontendDist: "../build"`.
- App identifier is `com.imbad.lokal`. Persistent files use XDG dirs under that identifier: config (`config.json`), data (`playlists.json`, `session.json`), cache (`tracks.json`, `covers/`). README documents legacy migration from the old cache location.
- Library scans and long metadata/loudness analyses run via `spawn_blocking` with cancel/discard commands and progress events; update the cached `tracks.json` after mutating tags so the UI cache stays consistent.

## Environment notes

- Linux build deps (WebKitGTK 4.1, ALSA, DBus, etc.) are listed in `README.md`; native compilation is required, and `src-tauri/Cargo.toml` uses edition 2024 and release LTO/`panic = "abort"`.
- Generated/ignored dirs: `build/`, `.svelte-kit/`, `node_modules/`, `src-tauri/target/`. Do not hand-edit generated output.
- Windows are declared in `src-tauri/tauri.conf.json` with label `main`; window capability permissions are in `src-tauri/capabilities/default.json` (add permissions there when using new Tauri APIs).

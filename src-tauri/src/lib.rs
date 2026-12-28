mod equalizer;
mod install;
mod library;
mod player;
mod playlists;
mod session;
mod symphonia_source;
mod visualizer;

use library::{Track, load_cache, save_cache, scan_dir};
use playlists::{Playlist, load_playlists, save_playlists};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use tauri::{Emitter, Manager};

fn cache_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_cache_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn config_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_config_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn data_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path()
        .app_data_dir()
        .unwrap_or_else(|_| PathBuf::from("."))
}

fn config_file(app: &tauri::AppHandle) -> PathBuf {
    config_dir(app).join("config.json")
}

fn read_config(app: &tauri::AppHandle) -> serde_json::Value {
    std::fs::read_to_string(config_file(app))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn write_config(app: &tauri::AppHandle, val: &serde_json::Value) {
    let dir = config_dir(app);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(val) {
        let _ = std::fs::write(config_file(app), s);
    }
}

/// Moves a persistent file from the legacy cache location to its new home.
/// Existing files at the destination are never overwritten.
fn migrate_legacy_file(cache_dir: &Path, dest_dir: &Path, name: &str) {
    let src = cache_dir.join(name);
    let dest = dest_dir.join(name);
    if src == dest || dest.exists() || !src.is_file() {
        return;
    }
    if std::fs::create_dir_all(dest_dir).is_err() {
        return;
    }
    if std::fs::rename(&src, &dest).is_ok() {
        return;
    }
    if let Ok(contents) = std::fs::read(&src) {
        if std::fs::write(&dest, contents).is_ok() {
            let _ = std::fs::remove_file(&src);
        }
    }
}

fn migrate_legacy_data(app: &tauri::AppHandle) {
    let cache = cache_dir(app);
    let config = config_dir(app);
    let data = data_dir(app);
    migrate_legacy_file(&cache, &config, "config.json");
    migrate_legacy_file(&cache, &data, "playlists.json");
    migrate_legacy_file(&cache, &data, "session.json");
}

#[derive(Serialize, Deserialize, Clone)]
struct Preferences {
    theme: String,
    accent: String,
    gapless: bool,
    output_device: Option<String>,
    #[serde(default = "default_normalization")]
    normalization: String,
    #[serde(default)]
    crossfade: bool,
    #[serde(default = "default_crossfade_secs")]
    crossfade_secs: f64,
    #[serde(default)]
    eq_enabled: bool,
    #[serde(default = "default_eq_gains")]
    eq_gains: Vec<f32>,
    #[serde(default)]
    auto_fetch_lyrics: bool,
}

fn default_normalization() -> String {
    "off".into()
}

fn default_crossfade_secs() -> f64 {
    4.0
}

fn default_eq_gains() -> Vec<f32> {
    vec![0.0; equalizer::BAND_COUNT]
}

fn clamp_crossfade_secs(value: f64) -> f64 {
    if value.is_finite() {
        value.clamp(1.0, 12.0)
    } else {
        4.0
    }
}

fn normalize_mode(value: &str) -> String {
    match value {
        "track" => "track".into(),
        "album" => "album".into(),
        _ => "off".into(),
    }
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            theme: "dark".into(),
            accent: "#7c5cff".into(),
            gapless: true,
            output_device: None,
            normalization: default_normalization(),
            crossfade: false,
            crossfade_secs: default_crossfade_secs(),
            eq_enabled: false,
            eq_gains: default_eq_gains(),
            auto_fetch_lyrics: false,
        }
    }
}

#[tauri::command]
fn get_preferences(app: tauri::AppHandle) -> Preferences {
    let cfg = read_config(&app);
    let defaults = Preferences::default();
    Preferences {
        theme: cfg
            .get("theme")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or(defaults.theme),
        accent: cfg
            .get("accent")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string())
            .unwrap_or(defaults.accent),
        gapless: cfg
            .get("gapless")
            .and_then(|v| v.as_bool())
            .unwrap_or(defaults.gapless),
        output_device: cfg
            .get("output_device")
            .and_then(|v| v.as_str())
            .map(|s| s.to_string()),
        normalization: normalize_mode(
            cfg.get("normalization")
                .and_then(|v| v.as_str())
                .unwrap_or("off"),
        ),
        crossfade: cfg
            .get("crossfade")
            .and_then(|v| v.as_bool())
            .unwrap_or(defaults.crossfade),
        crossfade_secs: clamp_crossfade_secs(
            cfg.get("crossfade_secs")
                .and_then(|v| v.as_f64())
                .unwrap_or(defaults.crossfade_secs),
        ),
        eq_enabled: cfg
            .get("eq_enabled")
            .and_then(|v| v.as_bool())
            .unwrap_or(defaults.eq_enabled),
        eq_gains: equalizer::normalize_gains_vec(
            &cfg.get("eq_gains")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_f64().map(|n| n as f32))
                        .collect::<Vec<f32>>()
                })
                .unwrap_or_default(),
        ),
        auto_fetch_lyrics: cfg
            .get("auto_fetch_lyrics")
            .and_then(|v| v.as_bool())
            .unwrap_or(defaults.auto_fetch_lyrics),
    }
}

#[tauri::command]
fn save_preferences(app: tauri::AppHandle, preferences: Preferences) {
    let mode = normalize_mode(&preferences.normalization);
    let mut cfg = read_config(&app);
    cfg["theme"] = serde_json::json!(preferences.theme);
    cfg["accent"] = serde_json::json!(preferences.accent);
    cfg["gapless"] = serde_json::json!(preferences.gapless);
    cfg["output_device"] = match preferences.output_device {
        Some(name) => serde_json::json!(name),
        None => serde_json::Value::Null,
    };
    cfg["normalization"] = serde_json::json!(mode);
    cfg["crossfade"] = serde_json::json!(preferences.crossfade);
    cfg["crossfade_secs"] = serde_json::json!(clamp_crossfade_secs(preferences.crossfade_secs));
    let eq_gains = equalizer::normalize_gains_vec(&preferences.eq_gains);
    cfg["eq_enabled"] = serde_json::json!(preferences.eq_enabled);
    cfg["eq_gains"] = serde_json::json!(eq_gains);
    cfg["auto_fetch_lyrics"] = serde_json::json!(preferences.auto_fetch_lyrics);
    write_config(&app, &cfg);
    player::set_normalization_mode(player::NormalizationMode::from_config(&mode));
    equalizer::set_config(preferences.eq_enabled, &eq_gains);
}

#[tauri::command]
fn preview_equalizer(enabled: bool, gains: Vec<f32>) {
    equalizer::set_config(enabled, &gains);
}

#[derive(Serialize)]
struct OutputDeviceEntry {
    name: String,
    is_default: bool,
}

#[tauri::command]
fn list_output_devices() -> Vec<OutputDeviceEntry> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    let host = rodio::cpal::default_host();
    let default_name = host.default_output_device().and_then(|d| d.name().ok());
    let mut out = Vec::new();
    if let Ok(devices) = host.output_devices() {
        for dev in devices {
            if let Ok(name) = dev.name() {
                let is_default = default_name.as_deref() == Some(name.as_str());
                out.push(OutputDeviceEntry { name, is_default });
            }
        }
    }
    out.sort_by(|a, b| {
        b.is_default
            .cmp(&a.is_default)
            .then_with(|| a.name.cmp(&b.name))
    });
    out.dedup_by(|a, b| a.name == b.name);
    out
}

#[tauri::command]
fn set_output_device(app: tauri::AppHandle, name: Option<String>) -> Result<(), String> {
    let selected = name.filter(|s| !s.trim().is_empty());
    player::set_output_device(selected.as_deref())?;
    let mut cfg = read_config(&app);
    cfg["output_device"] = match selected {
        Some(n) => serde_json::json!(n),
        None => serde_json::Value::Null,
    };
    write_config(&app, &cfg);
    Ok(())
}

#[derive(Serialize)]
struct CacheInfo {
    tracks_bytes: u64,
    covers_bytes: u64,
    covers_count: u64,
}

#[tauri::command]
fn get_cache_info(app: tauri::AppHandle) -> CacheInfo {
    let dir = cache_dir(&app);
    let tracks_bytes = std::fs::metadata(dir.join("tracks.json"))
        .map(|m| m.len())
        .unwrap_or(0);
    let mut covers_bytes = 0u64;
    let mut covers_count = 0u64;
    for entry in walkdir::WalkDir::new(dir.join("covers"))
        .into_iter()
        .filter_map(|e| e.ok())
    {
        if entry.path().is_file() {
            covers_count += 1;
            covers_bytes += entry.metadata().map(|m| m.len()).unwrap_or(0);
        }
    }
    CacheInfo {
        tracks_bytes,
        covers_bytes,
        covers_count,
    }
}

#[tauri::command]
fn clear_cache(app: tauri::AppHandle) -> Result<(), String> {
    let dir = cache_dir(&app);
    let tracks = dir.join("tracks.json");
    if tracks.exists() {
        std::fs::remove_file(&tracks).map_err(|e| e.to_string())?;
    }
    let covers = dir.join("covers");
    if covers.exists() {
        std::fs::remove_dir_all(&covers).map_err(|e| e.to_string())?;
    }
    Ok(())
}

#[tauri::command]
fn reset_app_data(app: tauri::AppHandle) {
    install::purge_all_data_and_exit(&app);
}

#[derive(Serialize)]
struct FolderEntry {
    name: String,
    path: String,
}

#[derive(Serialize)]
struct FolderListing {
    path: String,
    parent: Option<String>,
    home: String,
    music: String,
    dirs: Vec<FolderEntry>,
}

#[tauri::command]
fn list_subdirs(app: tauri::AppHandle, path: Option<String>) -> Result<FolderListing, String> {
    let home_path = app
        .path()
        .home_dir()
        .unwrap_or_else(|_| PathBuf::from("/home"));
    let home = home_path.to_string_lossy().to_string();
    let music = home_path.join("Music").to_string_lossy().to_string();

    let requested = path
        .filter(|p| !p.trim().is_empty())
        .unwrap_or_else(|| home.clone());
    let expanded = if requested == "~" {
        home.clone()
    } else if let Some(rest) = requested.strip_prefix("~/") {
        format!("{}/{}", home, rest)
    } else {
        requested
    };
    let mut current = PathBuf::from(&expanded);
    if !current.is_dir() {
        current = home_path.clone();
    }
    let parent = current
        .parent()
        .map(|p| p.to_string_lossy().to_string())
        .filter(|p| !p.is_empty());

    let mut dirs = Vec::new();
    if let Ok(rd) = std::fs::read_dir(&current) {
        for entry in rd.filter_map(|e| e.ok()) {
            let p = entry.path();
            let is_dir = entry.file_type().map(|t| t.is_dir()).unwrap_or(false) || p.is_dir();
            if !is_dir {
                continue;
            }
            let Some(name) = p.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            if name.starts_with('.') {
                continue;
            }
            dirs.push(FolderEntry {
                name: name.to_string(),
                path: p.to_string_lossy().to_string(),
            });
        }
    }
    dirs.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));

    Ok(FolderListing {
        path: current.to_string_lossy().to_string(),
        parent,
        home,
        music,
        dirs,
    })
}

#[tauri::command]
fn get_app_version() -> String {
    env!("CARGO_PKG_VERSION").to_string()
}

#[tauri::command]
fn get_default_music_dir(app: tauri::AppHandle) -> String {
    let home = app
        .path()
        .home_dir()
        .unwrap_or_else(|_| PathBuf::from("/home"));
    home.join("Music").to_string_lossy().to_string()
}

#[tauri::command]
fn get_music_dir(app: tauri::AppHandle) -> Option<String> {
    read_config(&app)
        .get("music_dir")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
}

#[tauri::command]
fn set_music_dir(app: tauri::AppHandle, dir: String) {
    let mut cfg = read_config(&app);
    cfg["music_dir"] = serde_json::Value::String(dir);
    write_config(&app, &cfg);
}

#[tauri::command]
fn get_volume(app: tauri::AppHandle) -> f32 {
    read_config(&app)
        .get("volume")
        .and_then(|v| v.as_f64())
        .map(|v| v as f32)
        .unwrap_or(0.75)
}

#[tauri::command]
fn load_library(app: tauri::AppHandle) -> Option<Vec<Track>> {
    load_cache(&cache_dir(&app))
}

#[tauri::command]
fn scan_library(app: tauri::AppHandle, root: String) -> Vec<Track> {
    let dir = cache_dir(&app);
    let covers = dir.join("covers");
    let tracks = scan_dir(PathBuf::from(root).as_path(), &covers);
    save_cache(&dir, &tracks);
    player::clear_replaygain_cache();
    tracks
}

#[tauri::command]
fn update_track_metadata(
    app: tauri::AppHandle,
    path: String,
    metadata: library::TrackEdit,
) -> Result<Track, String> {
    let dir = cache_dir(&app);
    let updated = library::update_track_tags(&path, &metadata, &dir.join("covers"))?;
    let mut tracks = load_cache(&dir).unwrap_or_default();
    if let Some(existing) = tracks.iter_mut().find(|t| t.path == updated.path) {
        *existing = updated.clone();
        save_cache(&dir, &tracks);
    }
    player::clear_replaygain_cache();
    Ok(updated)
}

#[tauri::command]
fn start_crossfade(
    next_path: String,
    duration_secs: f64,
    fade_secs: f64,
    for_path: String,
) -> Result<(), String> {
    player::start_crossfade(&next_path, duration_secs, fade_secs, &for_path)
}

#[tauri::command]
fn play_track(path: String) -> Result<(), String> {
    player::play(&path)
}

#[tauri::command]
fn prepare_track(path: String, secs: f64) -> Result<(), String> {
    player::prepare(&path, secs)
}

#[tauri::command]
fn load_session(app: tauri::AppHandle) -> Option<session::PlaybackSession> {
    session::load_session(&data_dir(&app))
}

#[tauri::command]
fn save_session(app: tauri::AppHandle, session: session::PlaybackSession) {
    session::save_session(&data_dir(&app), &session);
}

#[tauri::command]
fn toggle_pause() -> Result<bool, String> {
    player::toggle_pause()
}

#[tauri::command]
fn stop_audio() -> Result<(), String> {
    player::stop()
}

#[tauri::command]
fn set_volume(app: tauri::AppHandle, volume: f32) -> Result<(), String> {
    let clamped = volume.clamp(0.0, 1.0);
    let mut cfg = read_config(&app);
    cfg["volume"] = serde_json::json!(clamped);
    write_config(&app, &cfg);
    player::set_volume(clamped)
}

#[tauri::command]
async fn sleep_fade_out(secs: f64) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || player::sleep_fade_out(secs))
        .await
        .map_err(|e| e.to_string())?
}

#[tauri::command]
fn cancel_sleep_fade() {
    player::cancel_sleep_fade();
}

#[tauri::command]
fn seek_audio(secs: f64) -> Result<(), String> {
    player::queue_seek(secs);
    Ok(())
}

#[tauri::command]
fn get_position() -> Result<f64, String> {
    Ok(player::position())
}

#[tauri::command]
fn is_finished() -> Result<bool, String> {
    Ok(player::is_finished())
}

#[tauri::command]
fn get_spectrum(bands: Option<u32>) -> Vec<f32> {
    visualizer::spectrum(bands.unwrap_or(48) as usize)
}

#[tauri::command]
fn update_mpris_metadata(
    title: String,
    artist: String,
    album: String,
    duration_secs: u64,
    cover_path: Option<String>,
) {
    player::update_metadata(&title, &artist, &album, duration_secs, cover_path);
}

#[tauri::command]
fn preload_next(path: String, duration_secs: f64, for_path: String) -> Result<(), String> {
    player::preload_next(&path, duration_secs, &for_path)
}

#[tauri::command]
fn discard_preload() -> Result<(), String> {
    player::discard_preload();
    Ok(())
}

#[tauri::command]
fn preloaded_path() -> Result<Option<String>, String> {
    Ok(player::preloaded_path())
}

#[tauri::command]
fn is_boundary_passed(for_path: String) -> Result<bool, String> {
    Ok(player::is_boundary_passed(&for_path))
}

#[tauri::command]
fn promote_preloaded(for_path: String) -> Result<(), String> {
    player::promote_preloaded(&for_path);
    Ok(())
}

#[tauri::command]
fn set_current_duration(for_path: String, secs: f64) -> Result<(), String> {
    player::set_current_duration(&for_path, secs);
    Ok(())
}

#[tauri::command]
fn load_playlists_command(app: tauri::AppHandle) -> Vec<Playlist> {
    load_playlists(&data_dir(&app))
}

#[tauri::command]
fn save_playlists_command(app: tauri::AppHandle, playlists: Vec<Playlist>) {
    save_playlists(&data_dir(&app), &playlists);
}

#[tauri::command]
fn load_lyrics(path: String) -> Option<String> {
    let audio = Path::new(&path);
    let lrc = audio.with_extension("lrc");
    std::fs::read_to_string(lrc).ok()
}

#[derive(Deserialize)]
struct LrcLibGet {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

#[derive(Deserialize)]
struct LrcLibSearchItem {
    #[serde(rename = "syncedLyrics")]
    synced_lyrics: Option<String>,
    #[serde(rename = "plainLyrics")]
    plain_lyrics: Option<String>,
}

#[tauri::command]
async fn fetch_lyrics(
    path: String,
    artist: String,
    title: String,
    album: String,
    duration_secs: u64,
) -> Result<Option<String>, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("Lokal/", env!("CARGO_PKG_VERSION"), " (https://github.com/imbad/lokal)"))
        .build()
        .map_err(|e| e.to_string())?;
    let lyrics = lookup_lyrics(&client, &artist, &title, &album, duration_secs).await;
    if let Some(ref text) = lyrics {
        let lrc = Path::new(&path).with_extension("lrc");
        let _ = std::fs::write(lrc, text);
    }
    Ok(lyrics)
}

async fn lookup_lyrics(
    client: &reqwest::Client,
    artist: &str,
    title: &str,
    album: &str,
    duration_secs: u64,
) -> Option<String> {
    let get_url = format!(
        "https://lrclib.net/api/get?artist_name={}&track_name={}&album_name={}&duration={}",
        url_encode(artist),
        url_encode(title),
        url_encode(album),
        duration_secs
    );

    if let Ok(resp) = client.get(&get_url).send().await {
        if resp.status().is_success() {
            if let Ok(item) = resp.json::<LrcLibGet>().await {
                if let Some(s) = item.synced_lyrics.or(item.plain_lyrics) {
                    return Some(s);
                }
            }
        }
    }

    let search_url = format!(
        "https://lrclib.net/api/search?artist_name={}&track_name={}",
        url_encode(artist),
        url_encode(title)
    );
    if let Ok(resp) = client.get(&search_url).send().await {
        if resp.status().is_success() {
            if let Ok(items) = resp.json::<Vec<LrcLibSearchItem>>().await {
                for item in &items {
                    if let Some(s) = &item.synced_lyrics {
                        return Some(s.clone());
                    }
                }
                for item in &items {
                    if let Some(p) = &item.plain_lyrics {
                        return Some(p.clone());
                    }
                }
            }
        }
    }

    None
}

#[derive(Deserialize)]
struct BatchTrack {
    path: String,
    artist: String,
    title: String,
    album: String,
    duration_secs: u64,
}

#[derive(Serialize)]
struct BatchResult {
    found: u32,
    skipped: u32,
    failed: u32,
}

#[derive(Serialize, Clone)]
struct LyricsProgress {
    done: u32,
    total: u32,
    title: String,
}

#[tauri::command]
async fn fetch_lyrics_batch(
    app: tauri::AppHandle,
    tracks: Vec<BatchTrack>,
) -> Result<BatchResult, String> {
    let client = reqwest::Client::builder()
        .user_agent(concat!("Lokal/", env!("CARGO_PKG_VERSION"), " (https://github.com/imbad/lokal)"))
        .build()
        .map_err(|e| e.to_string())?;

    let total = tracks.len() as u32;
    let mut found = 0u32;
    let mut skipped = 0u32;
    let mut failed = 0u32;
    let mut done = 0u32;

    for t in &tracks {
        let lrc = Path::new(&t.path).with_extension("lrc");
        if lrc.exists() {
            skipped += 1;
        } else {
            match lookup_lyrics(&client, &t.artist, &t.title, &t.album, t.duration_secs).await {
                Some(text) => match std::fs::write(&lrc, text) {
                    Ok(_) => found += 1,
                    Err(_) => failed += 1,
                },
                None => failed += 1,
            }
            tokio::time::sleep(std::time::Duration::from_millis(200)).await;
        }
        done += 1;
        let _ = app.emit(
            "lyrics:progress",
            LyricsProgress {
                done,
                total,
                title: t.title.clone(),
            },
        );
    }

    Ok(BatchResult {
        found,
        skipped,
        failed,
    })
}

fn url_encode(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char);
            }
            b' ' => out.push('+'),
            _ => {
                out.push_str(&format!("%{:02X}", b));
            }
        }
    }
    out
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .setup(|app| {
            player::set_app_handle(app.handle().clone());
            migrate_legacy_data(app.handle());
            let cfg = read_config(app.handle());
            let mode = cfg
                .get("normalization")
                .and_then(|v| v.as_str())
                .unwrap_or("off");
            player::set_normalization_mode(player::NormalizationMode::from_config(mode));
            let eq_enabled = cfg
                .get("eq_enabled")
                .and_then(|v| v.as_bool())
                .unwrap_or(false);
            let eq_gains: Vec<f32> = cfg
                .get("eq_gains")
                .and_then(|v| v.as_array())
                .map(|arr| {
                    arr.iter()
                        .filter_map(|v| v.as_f64().map(|n| n as f32))
                        .collect()
                })
                .unwrap_or_default();
            equalizer::set_config(eq_enabled, &eq_gains);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            get_default_music_dir,
            get_music_dir,
            set_music_dir,
            get_volume,
            get_preferences,
            save_preferences,
            preview_equalizer,
            list_output_devices,
            set_output_device,
            get_cache_info,
            clear_cache,
            reset_app_data,
            list_subdirs,
            get_app_version,
            load_library,
            scan_library,
            update_track_metadata,
            start_crossfade,
            play_track,
            prepare_track,
            load_session,
            save_session,
            toggle_pause,
            stop_audio,
            set_volume,
            sleep_fade_out,
            cancel_sleep_fade,
            seek_audio,
            get_position,
            is_finished,
            get_spectrum,
            update_mpris_metadata,
            preload_next,
            discard_preload,
            preloaded_path,
            is_boundary_passed,
            promote_preloaded,
            set_current_duration,
            load_playlists_command,
            save_playlists_command,
            load_lyrics,
            fetch_lyrics,
            fetch_lyrics_batch,
            install::get_install_status,
            install::install_app,
            install::uninstall_app
        ])
        .build(tauri::generate_context!())
        .expect("error while running Lokal")
        .run(|_, event| {
            if let tauri::RunEvent::Exit = event {
                install::purge_pending_data();
            }
        });
}

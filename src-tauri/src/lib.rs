mod library;
mod player;
mod symphonia_source;

use library::{load_cache, save_cache, scan_dir, Track};
use std::path::PathBuf;
use tauri::Manager;

fn cache_dir(app: &tauri::AppHandle) -> PathBuf {
    app.path().app_cache_dir().unwrap_or_else(|_| PathBuf::from("."))
}

fn config_file(app: &tauri::AppHandle) -> PathBuf {
    cache_dir(app).join("config.json")
}

fn read_config(app: &tauri::AppHandle) -> serde_json::Value {
    std::fs::read_to_string(config_file(app))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_else(|| serde_json::json!({}))
}

fn write_config(app: &tauri::AppHandle, val: &serde_json::Value) {
    let dir = cache_dir(app);
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(s) = serde_json::to_string_pretty(val) {
        let _ = std::fs::write(config_file(app), s);
    }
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
fn load_library(app: tauri::AppHandle) -> Option<Vec<Track>> {
    load_cache(&cache_dir(&app))
}

#[tauri::command]
fn scan_library(app: tauri::AppHandle, root: String) -> Vec<Track> {
    let dir = cache_dir(&app);
    let covers = dir.join("covers");
    let tracks = scan_dir(PathBuf::from(root).as_path(), &covers);
    save_cache(&dir, &tracks);
    tracks
}

#[tauri::command]
fn play_track(path: String) -> Result<(), String> {
    player::play(&path)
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
fn set_volume(volume: f32) -> Result<(), String> {
    player::set_volume(volume)
}

#[tauri::command]
fn seek_audio(secs: u64) -> Result<(), String> {
    std::thread::spawn(move || {
        let _ = player::seek(secs);
    });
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

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(tauri::generate_handler![
            get_default_music_dir,
            get_music_dir,
            set_music_dir,
            load_library,
            scan_library,
            play_track,
            toggle_pause,
            stop_audio,
            set_volume,
            seek_audio,
            get_position,
            is_finished
        ])
        .run(tauri::generate_context!())
        .expect("error while running Lokal");
}
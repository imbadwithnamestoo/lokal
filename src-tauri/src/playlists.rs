use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone)]
pub struct Playlist {
    pub id: String,
    pub name: String,
    pub track_ids: Vec<String>,
    pub created_secs: u64,
}

pub fn load_playlists(data_dir: &Path) -> Vec<Playlist> {
    let file = data_dir.join("playlists.json");
    std::fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_playlists(data_dir: &Path, playlists: &[Playlist]) {
    if std::fs::create_dir_all(data_dir).is_err() {
        return;
    }
    let file = data_dir.join("playlists.json");
    if let Ok(json) = serde_json::to_string_pretty(playlists) {
        let _ = std::fs::write(file, json);
    }
}

use serde::{Deserialize, Serialize};
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PlaybackSession {
    pub queue_ids: Vec<String>,
    pub original_queue_ids: Vec<String>,
    pub selected_id: Option<String>,
    pub queue_index: i64,
    pub shuffle: bool,
    pub repeat: String,
    pub position_secs: f64,
}

pub fn load_session(data_dir: &Path) -> Option<PlaybackSession> {
    let file = data_dir.join("session.json");
    std::fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
}

pub fn save_session(data_dir: &Path, session: &PlaybackSession) {
    if std::fs::create_dir_all(data_dir).is_err() {
        return;
    }
    let file = data_dir.join("session.json");
    let tmp = data_dir.join("session.json.tmp");
    if let Ok(json) = serde_json::to_string_pretty(session) {
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(tmp, file);
        }
    }
}

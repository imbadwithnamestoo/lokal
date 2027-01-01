use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::Path;

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PlayStats {
    pub play_count: u32,
    pub last_played_secs: u64,
}

#[derive(Serialize, Deserialize, Clone, Debug, Default)]
#[serde(default)]
pub struct PlayHistory {
    pub tracks: BTreeMap<String, PlayStats>,
}

pub fn load_history(data_dir: &Path) -> PlayHistory {
    let file = data_dir.join("history.json");
    std::fs::read_to_string(file)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save_history(data_dir: &Path, history: &PlayHistory) {
    if std::fs::create_dir_all(data_dir).is_err() {
        return;
    }
    let file = data_dir.join("history.json");
    let tmp = data_dir.join("history.json.tmp");
    if let Ok(json) = serde_json::to_string_pretty(history) {
        if std::fs::write(&tmp, json).is_ok() {
            let _ = std::fs::rename(tmp, file);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn history_round_trips_through_disk() {
        let dir = std::env::temp_dir().join(format!(
            "lokalmusic-history-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map(|d| d.as_nanos())
                .unwrap_or(0)
        ));
        let mut history = PlayHistory::default();
        history.tracks.insert(
            "track-1".into(),
            PlayStats {
                play_count: 3,
                last_played_secs: 1_700_000_000,
            },
        );
        save_history(&dir, &history);
        let loaded = load_history(&dir);
        let stats = loaded.tracks.get("track-1").expect("track stats present");
        assert_eq!(stats.play_count, 3);
        assert_eq!(stats.last_played_secs, 1_700_000_000);
        let _ = std::fs::remove_dir_all(&dir);
    }
}

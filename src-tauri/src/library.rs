use lofty::prelude::*;
use lofty::probe::Probe;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;
use walkdir::WalkDir;

#[derive(Serialize, Deserialize, Clone)]
pub struct Track {
    pub id: String,
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub track_number: Option<u32>,
    pub duration_secs: u64,
    pub bitrate_kbps: Option<u32>,
    pub sample_rate_hz: Option<u32>,
    pub bit_depth: Option<u8>,
    pub cover_path: Option<String>,
    pub added_secs: u64,
}

const AUDIO_EXTS: &[&str] = &["mp3", "flac", "ogg", "m4a", "wav"];

pub fn load_cache(cache_dir: &Path) -> Option<Vec<Track>> {
    let file = cache_dir.join("tracks.json");
    let data = std::fs::read_to_string(file).ok()?;
    serde_json::from_str(&data).ok()
}

pub fn save_cache(cache_dir: &Path, tracks: &[Track]) {
    if std::fs::create_dir_all(cache_dir).is_err() {
        return;
    }
    let file = cache_dir.join("tracks.json");
    if let Ok(json) = serde_json::to_string(tracks) {
        let _ = std::fs::write(file, json);
    }
}

pub fn scan_dir(root: &Path, cover_cache: &Path) -> Vec<Track> {
    std::fs::create_dir_all(cover_cache).ok();
    let mut tracks = Vec::new();

    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_file() { continue; }
        let ext = path.extension().and_then(|e| e.to_str()).unwrap_or("").to_lowercase();
        if !AUDIO_EXTS.contains(&ext.as_str()) { continue; }

        let Ok(tagged) = Probe::open(path).and_then(|p| p.read()) else { continue; };
        let props = tagged.properties();
        let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

        let title = tag.and_then(|t| t.title().map(|s| s.to_string()))
            .unwrap_or_else(|| path.file_stem().unwrap().to_string_lossy().to_string());
        let artist = tag.and_then(|t| t.artist().map(|s| s.to_string()))
            .unwrap_or_else(|| "Unknown Artist".into());
        let album = tag.and_then(|t| t.album().map(|s| s.to_string()))
            .unwrap_or_else(|| "Unknown Album".into());
        let track_number = tag.and_then(|t| t.track());

        let id = format!("{:x}", hash_path(path.to_string_lossy().as_ref()));

        let added_secs = std::fs::metadata(path)
            .and_then(|m| m.modified())
            .ok()
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);

        let cover_path = tag
            .and_then(|t| t.pictures().first())
            .and_then(|pic| {
                let out = cover_cache.join(format!("{id}.jpg"));
                if !out.exists() {
                    std::fs::write(&out, pic.data()).ok()?;
                }
                Some(out.to_string_lossy().to_string())
            });

        tracks.push(Track {
            id,
            path: path.to_string_lossy().to_string(),
            title,
            artist,
            album,
            track_number,
            duration_secs: props.duration().as_secs(),
            bitrate_kbps: props.audio_bitrate(),
            sample_rate_hz: props.sample_rate(),
            bit_depth: props.bit_depth().map(|b| b as u8),
            cover_path,
            added_secs,
        });
    }

    tracks.sort_by(|a, b| {
        a.album
            .to_lowercase()
            .cmp(&b.album.to_lowercase())
            .then_with(|| a.artist.to_lowercase().cmp(&b.artist.to_lowercase()))
            .then_with(|| match (a.track_number, b.track_number) {
                (Some(na), Some(nb)) => na.cmp(&nb),
                (Some(_), None) => std::cmp::Ordering::Less,
                (None, Some(_)) => std::cmp::Ordering::Greater,
                (None, None) => a.title.to_lowercase().cmp(&b.title.to_lowercase()),
            })
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });

    tracks
}

fn hash_path(s: &str) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}
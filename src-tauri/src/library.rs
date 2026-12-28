use lofty::config::WriteOptions;
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::Tag;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use std::path::Path;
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
    #[serde(default)]
    pub album_artist: Option<String>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub disc_number: Option<u32>,
}

#[derive(Deserialize, Default)]
pub struct TrackEdit {
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub artist: String,
    #[serde(default)]
    pub album: String,
    #[serde(default)]
    pub album_artist: Option<String>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub track_number: Option<u32>,
    #[serde(default)]
    pub disc_number: Option<u32>,
    #[serde(default)]
    pub year: Option<u32>,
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
    let mut used_covers: HashSet<String> = HashSet::new();

    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_lowercase();
        if !AUDIO_EXTS.contains(&ext.as_str()) {
            continue;
        }

        if let Some(track) = read_track(path, cover_cache, Some(&mut used_covers)) {
            tracks.push(track);
        }
    }

    if let Ok(entries) = std::fs::read_dir(cover_cache) {
        for entry in entries.filter_map(|e| e.ok()) {
            let path = entry.path();
            if !path.is_file() {
                continue;
            }
            let name = entry.file_name().to_string_lossy().to_string();
            if !used_covers.contains(&name) {
                let _ = std::fs::remove_file(path);
            }
        }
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

fn read_track(
    path: &Path,
    cover_cache: &Path,
    mut used_covers: Option<&mut HashSet<String>>,
) -> Option<Track> {
    let tagged = Probe::open(path).and_then(|p| p.read()).ok()?;
    let props = tagged.properties();
    let tag = tagged.primary_tag().or_else(|| tagged.first_tag());

    let title = tag
        .and_then(|t| t.title().map(|s| s.to_string()))
        .unwrap_or_else(|| {
            path.file_stem()
                .map(|s| s.to_string_lossy().to_string())
                .unwrap_or_else(|| "Untitled".into())
        });
    let artist = tag
        .and_then(|t| t.artist().map(|s| s.to_string()))
        .unwrap_or_else(|| "Unknown Artist".into());
    let album = tag
        .and_then(|t| t.album().map(|s| s.to_string()))
        .unwrap_or_else(|| "Unknown Album".into());
    let track_number = tag.and_then(|t| t.track());
    let album_artist = tag.and_then(|t| {
        let value = t.get_string(&ItemKey::AlbumArtist)?.trim();
        (!value.is_empty()).then(|| value.to_string())
    });
    let genre = tag.and_then(|t| t.genre().map(|s| s.to_string()));
    let year = tag.and_then(|t| t.year());
    let disc_number = tag.and_then(|t| t.disk());

    let id = format!("{:x}", hash_path(path.to_string_lossy().as_ref()));

    let added_secs = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let cover_path = tag.and_then(|t| t.pictures().first()).and_then(|pic| {
        let data = pic.data();
        if data.is_empty() {
            return None;
        }
        let file_name = format!("{id}-{:x}.jpg", hash_bytes(data));
        let out = cover_cache.join(&file_name);
        if !out.exists() {
            std::fs::create_dir_all(cover_cache).ok()?;
            std::fs::write(&out, data).ok()?;
        }
        if let Some(used) = used_covers.as_deref_mut() {
            used.insert(file_name);
        }
        Some(out.to_string_lossy().to_string())
    });

    Some(Track {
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
        album_artist,
        genre,
        year,
        disc_number,
    })
}

pub fn update_track_tags(
    path: &str,
    edit: &TrackEdit,
    cover_cache: &Path,
) -> Result<Track, String> {
    let file_path = Path::new(path);
    let mut tagged = Probe::open(file_path)
        .and_then(|p| p.read())
        .map_err(|e| e.to_string())?;

    let tag_type = tagged.primary_tag_type();
    if tagged.primary_tag_mut().is_none() {
        tagged.insert_tag(Tag::new(tag_type));
    }
    let tag = tagged
        .primary_tag_mut()
        .ok_or_else(|| "file format does not support tags".to_string())?;

    let set_text = |value: &str| -> Option<String> {
        let trimmed = value.trim();
        (!trimmed.is_empty()).then(|| trimmed.to_string())
    };

    match set_text(&edit.title) {
        Some(v) => tag.set_title(v),
        None => tag.remove_title(),
    }
    match set_text(&edit.artist) {
        Some(v) => tag.set_artist(v),
        None => tag.remove_artist(),
    }
    match set_text(&edit.album) {
        Some(v) => tag.set_album(v),
        None => tag.remove_album(),
    }
    match edit.album_artist.as_deref().and_then(set_text) {
        Some(v) => {
            tag.insert_text(ItemKey::AlbumArtist, v);
        }
        None => tag.remove_key(&ItemKey::AlbumArtist),
    }
    match edit.genre.as_deref().and_then(set_text) {
        Some(v) => tag.set_genre(v),
        None => tag.remove_genre(),
    }
    match edit.track_number {
        Some(n) if n > 0 => tag.set_track(n),
        _ => tag.remove_track(),
    }
    match edit.disc_number {
        Some(n) if n > 0 => tag.set_disk(n),
        _ => tag.remove_disk(),
    }
    match edit.year {
        Some(n) if n > 0 => tag.set_year(n),
        _ => tag.remove_year(),
    }

    tagged
        .save_to_path(file_path, WriteOptions::default())
        .map_err(|e| e.to_string())?;

    read_track(file_path, cover_cache, None).ok_or_else(|| "failed to reload track".to_string())
}

fn hash_path(s: &str) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    s.hash(&mut h);
    h.finish()
}

fn hash_bytes(bytes: &[u8]) -> u64 {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};
    let mut h = DefaultHasher::new();
    bytes.hash(&mut h);
    h.finish()
}

use lofty::config::WriteOptions;
use lofty::picture::{MimeType, Picture, PictureType};
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, ItemValue, Tag, TagItem, TagType};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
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
    pub genres: Vec<String>,
    #[serde(default)]
    pub year: Option<u32>,
    #[serde(default)]
    pub disc_number: Option<u32>,
    /// File modification time used for incremental scans (milliseconds since epoch).
    #[serde(default)]
    pub file_mtime: u64,
    /// File size in bytes used for incremental scans.
    #[serde(default)]
    pub file_size: u64,
    #[serde(default)]
    pub has_embedded_cover: bool,
    #[serde(default)]
    pub folder_cover_path: Option<String>,
    #[serde(default)]
    pub folder_cover_mtime: u64,
    #[serde(default)]
    pub folder_cover_size: u64,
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
    pub genres: Option<Vec<String>>,
    #[serde(default)]
    pub track_number: Option<u32>,
    #[serde(default)]
    pub disc_number: Option<u32>,
    #[serde(default)]
    pub year: Option<u32>,
    /// Path to a new cover image to embed.
    #[serde(default)]
    pub cover_path: Option<String>,
    /// Remove all embedded pictures instead of replacing them.
    #[serde(default)]
    pub remove_cover: bool,
}

#[derive(Deserialize)]
pub struct TrackMetadataUpdate {
    pub path: String,
    pub metadata: TrackEdit,
}

#[derive(Serialize)]
pub struct TrackMetadataFailure {
    pub path: String,
    pub error: String,
}

#[derive(Serialize)]
pub struct TrackMetadataUpdateResult {
    pub updated: Vec<Track>,
    pub failures: Vec<TrackMetadataFailure>,
}

#[derive(Serialize, Clone)]
pub struct ScanProgress {
    pub phase: String,
    pub done: u32,
    pub total: u32,
    pub path: String,
    pub added: u32,
    pub updated: u32,
    pub removed: u32,
    pub unchanged: u32,
}

pub struct ScanOutcome {
    pub tracks: Vec<Track>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FileStamp {
    pub path: String,
    pub mtime: u64,
    pub size: u64,
}

#[derive(Clone)]
struct FolderCover {
    path: PathBuf,
    mtime: u64,
    size: u64,
}

struct ScanContext<'a> {
    cover_cache: &'a Path,
    used_covers: &'a mut HashSet<String>,
    folder_covers: &'a mut HashMap<PathBuf, Option<FolderCover>>,
}

const AUDIO_EXTS: &[&str] = &["mp3", "flac", "ogg", "m4a", "wav"];
const FOLDER_COVER_STEMS: &[&str] = &["cover", "folder", "front", "album"];
const COVER_EXTS: &[&str] = &["jpg", "jpeg", "png", "webp", "bmp", "gif", "tif", "tiff"];

static SCAN_BUSY: AtomicBool = AtomicBool::new(false);
static SCAN_CANCEL: AtomicBool = AtomicBool::new(false);

struct ScanGuard;

impl ScanGuard {
    fn acquire() -> Result<Self, String> {
        if SCAN_BUSY.swap(true, Ordering::SeqCst) {
            return Err("A library scan is already running".to_string());
        }
        SCAN_CANCEL.store(false, Ordering::SeqCst);
        Ok(Self)
    }
}

impl Drop for ScanGuard {
    fn drop(&mut self) {
        SCAN_CANCEL.store(false, Ordering::SeqCst);
        SCAN_BUSY.store(false, Ordering::SeqCst);
    }
}

pub fn cancel_scan() {
    SCAN_CANCEL.store(true, Ordering::SeqCst);
}

/// Normalizes genre values from tags or the UI: trims, splits common
/// multi-value separators, removes empties, and deduplicates case-insensitively.
pub fn normalize_genres(values: &[String]) -> Vec<String> {
    let mut out = Vec::new();
    let mut seen = HashSet::new();
    for value in values {
        for part in value.split([';', '\0']) {
            let name = part.trim();
            if name.is_empty() {
                continue;
            }
            let key = name.to_lowercase();
            if seen.insert(key) {
                out.push(name.to_string());
            }
        }
    }
    out
}

pub fn read_tag_genres(tag: &Tag) -> Vec<String> {
    let values: Vec<String> = tag
        .get_strings(&ItemKey::Genre)
        .map(str::to_string)
        .collect();
    normalize_genres(&values)
}

pub fn write_tag_genres(tag: &mut Tag, genres: &[String]) {
    let normalized = normalize_genres(genres);
    tag.remove_key(&ItemKey::Genre);
    let Some((first, rest)) = normalized.split_first() else {
        return;
    };
    if tag.tag_type() == TagType::Id3v2 {
        // ID3v2 keeps genres in a single TCON frame. Duplicate frames are
        // discarded when read back, so store multiple values NUL-separated.
        tag.insert_text(ItemKey::Genre, normalized.join("\0"));
        return;
    }
    tag.insert_text(ItemKey::Genre, first.clone());
    for genre in rest {
        tag.push(TagItem::new(
            ItemKey::Genre,
            ItemValue::Text(genre.clone()),
        ));
    }
}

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
        let tmp = cache_dir.join(".tracks.json.tmp");
        if std::fs::write(&tmp, json).is_ok() && std::fs::rename(&tmp, &file).is_err() {
            let _ = std::fs::remove_file(&tmp);
        }
    }
}

const VARIOUS_ARTISTS: &str = "Various Artists";

fn track_album_artist(track: &Track) -> &str {
    track
        .album_artist
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| track.artist.trim())
}

fn folder_key(path: &str) -> Option<String> {
    path.rfind(|c| c == '/' || c == '\\')
        .map(|index| path[..index].to_string())
}

/// Mirrors the frontend inference rule: tracks in the same folder sharing an
/// album title, with no album-artist tag and multiple track artists, belong to
/// a Various Artists compilation. Folder scoping keeps unrelated albums with
/// the same title from being merged.
fn infer_album_artists(tracks: &[Track]) -> HashMap<String, String> {
    struct Group {
        paths: Vec<String>,
        explicit_album_artists: HashSet<String>,
        track_artists: HashSet<String>,
    }

    let mut groups: HashMap<(String, String), Group> = HashMap::new();
    for track in tracks {
        let album = track.album.trim();
        if album.is_empty() {
            continue;
        }
        let Some(folder) = folder_key(&track.path) else {
            continue;
        };
        let group = groups
            .entry((folder, album.to_lowercase()))
            .or_insert_with(|| Group {
                paths: Vec::new(),
                explicit_album_artists: HashSet::new(),
                track_artists: HashSet::new(),
            });
        group.paths.push(track.path.clone());
        if let Some(album_artist) = track.album_artist.as_deref().map(str::trim) {
            if !album_artist.is_empty() {
                group.explicit_album_artists.insert(album_artist.to_string());
            }
        }
        let artist = track.artist.trim();
        if !artist.is_empty() {
            group.track_artists.insert(artist.to_lowercase());
        }
    }

    let mut inferred = HashMap::new();
    for group in groups.values() {
        if !group.explicit_album_artists.is_empty() || group.track_artists.len() <= 1 {
            continue;
        }
        for path in &group.paths {
            inferred.insert(path.clone(), VARIOUS_ARTISTS.to_string());
        }
    }
    inferred
}

fn disc_order(track: &Track) -> u32 {
    track
        .disc_number
        .filter(|disc| *disc > 0)
        .unwrap_or(1)
}

fn compare_tracks_with(
    a: &Track,
    b: &Track,
    inferred_album_artists: Option<&HashMap<String, String>>,
) -> std::cmp::Ordering {
    let album_artist = |track: &Track| -> String {
        inferred_album_artists
            .and_then(|map| map.get(&track.path))
            .map(String::as_str)
            .unwrap_or_else(|| track_album_artist(track))
            .to_lowercase()
    };
    a.album
        .trim()
        .to_lowercase()
        .cmp(&b.album.trim().to_lowercase())
        .then_with(|| album_artist(a).cmp(&album_artist(b)))
        .then_with(|| disc_order(a).cmp(&disc_order(b)))
        .then_with(|| match (a.track_number, b.track_number) {
            (Some(na), Some(nb)) => na.cmp(&nb),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => std::cmp::Ordering::Equal,
        })
        .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
        .then_with(|| a.path.cmp(&b.path))
}

pub fn compare_tracks(a: &Track, b: &Track) -> std::cmp::Ordering {
    compare_tracks_with(a, b, None)
}

pub fn sort_tracks(tracks: &mut [Track]) {
    let inferred = infer_album_artists(tracks);
    if inferred.is_empty() {
        tracks.sort_by(compare_tracks);
    } else {
        tracks.sort_by(|a, b| compare_tracks_with(a, b, Some(&inferred)));
    }
}

fn is_audio_path(path: &Path) -> bool {
    let ext = path
        .extension()
        .and_then(|e| e.to_str())
        .unwrap_or("")
        .to_lowercase();
    AUDIO_EXTS.contains(&ext.as_str())
}

fn folder_cover_rank(name: &str) -> Option<(usize, usize)> {
    let lower = name.to_lowercase();
    let path = Path::new(&lower);
    let stem = path.file_stem()?.to_str()?;
    let ext = path.extension()?.to_str()?;
    let stem_rank = FOLDER_COVER_STEMS.iter().position(|s| *s == stem)?;
    let ext_rank = COVER_EXTS.iter().position(|e| *e == ext)?;
    Some((stem_rank, ext_rank))
}

fn file_stamp(path: &Path) -> Option<(u64, u64)> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() {
        return None;
    }
    let mtime = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs().saturating_mul(1000) + u64::from(d.subsec_millis()))
        .unwrap_or(0);
    Some((mtime, meta.len()))
}

fn find_folder_cover(dir: &Path) -> Option<FolderCover> {
    let entries = std::fs::read_dir(dir).ok()?;
    let mut candidates: Vec<((usize, usize), PathBuf)> = Vec::new();
    for entry in entries.filter_map(|e| e.ok()) {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        if let Some(rank) = folder_cover_rank(name) {
            candidates.push((rank, path));
        }
    }
    candidates.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
    for (_, path) in candidates {
        if let Some((mtime, size)) = file_stamp(&path) {
            return Some(FolderCover { path, mtime, size });
        }
    }
    None
}

fn get_folder_cover(
    dir: &Path,
    cache: &mut HashMap<PathBuf, Option<FolderCover>>,
) -> Option<FolderCover> {
    if let Some(existing) = cache.get(dir) {
        return existing.clone();
    }
    let found = find_folder_cover(dir);
    cache.insert(dir.to_path_buf(), found.clone());
    found
}

fn select_embedded_picture(pictures: &[Picture]) -> Option<&Picture> {
    let mut fallback = None;
    for picture in pictures {
        if picture.data().is_empty() {
            continue;
        }
        if picture.pic_type() == PictureType::CoverFront {
            return Some(picture);
        }
        if fallback.is_none() {
            fallback = Some(picture);
        }
    }
    fallback
}

fn cover_extension(data: &[u8], mime: Option<&MimeType>, fallback_ext: Option<&str>) -> String {
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return "jpg".into();
    }
    if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return "png".into();
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return "gif".into();
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return "webp".into();
    }
    if data.starts_with(b"BM") {
        return "bmp".into();
    }
    if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        return "tif".into();
    }
    if let Some(mime) = mime {
        match mime {
            MimeType::Jpeg => return "jpg".into(),
            MimeType::Png => return "png".into(),
            MimeType::Gif => return "gif".into(),
            MimeType::Bmp => return "bmp".into(),
            MimeType::Tiff => return "tif".into(),
            _ => {}
        }
    }
    if let Some(ext) = fallback_ext {
        let ext = ext.trim_start_matches('.').to_lowercase();
        let normalized = match ext.as_str() {
            "jpeg" | "jpg" => "jpg",
            "png" => "png",
            "gif" => "gif",
            "webp" => "webp",
            "bmp" => "bmp",
            "tif" | "tiff" => "tif",
            _ => "",
        };
        if !normalized.is_empty() {
            return normalized.into();
        }
    }
    "jpg".into()
}

fn cover_mime_type(data: &[u8]) -> Option<MimeType> {
    if data.starts_with(&[0xFF, 0xD8, 0xFF]) {
        return Some(MimeType::Jpeg);
    }
    if data.starts_with(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]) {
        return Some(MimeType::Png);
    }
    if data.starts_with(b"GIF87a") || data.starts_with(b"GIF89a") {
        return Some(MimeType::Gif);
    }
    if data.len() >= 12 && &data[0..4] == b"RIFF" && &data[8..12] == b"WEBP" {
        return Some(MimeType::Unknown("image/webp".into()));
    }
    if data.starts_with(b"BM") {
        return Some(MimeType::Bmp);
    }
    if data.starts_with(b"II*\0") || data.starts_with(b"MM\0*") {
        return Some(MimeType::Tiff);
    }
    None
}

const MAX_COVER_BYTES: u64 = 10 * 1024 * 1024;

pub fn read_cover_image(path: &str) -> Result<(Vec<u8>, MimeType), String> {
    let file = Path::new(path);
    let metadata = std::fs::metadata(file).map_err(|_| "Could not read the selected cover image.".to_string())?;
    if !metadata.is_file() {
        return Err("Select an image file for the cover.".into());
    }
    if metadata.len() == 0 {
        return Err("The selected image file is empty.".into());
    }
    if metadata.len() > MAX_COVER_BYTES {
        return Err("Cover image must be 10 MB or smaller.".into());
    }
    let data = std::fs::read(file).map_err(|_| "Could not read the selected cover image.".to_string())?;
    let mime_type = cover_mime_type(&data)
        .ok_or_else(|| "Unsupported image format. Use JPEG, PNG, WebP, GIF, BMP, or TIFF.".to_string())?;
    Ok((data, mime_type))
}

fn write_cover_file(
    cover_cache: &Path,
    used_covers: &mut HashSet<String>,
    file_name: &str,
    data: &[u8],
) -> Option<String> {
    if data.is_empty() {
        return None;
    }
    let out = cover_cache.join(file_name);
    if !out.exists() {
        std::fs::create_dir_all(cover_cache).ok()?;
        let tmp = cover_cache.join(format!(".{file_name}.tmp"));
        std::fs::write(&tmp, data).ok()?;
        if std::fs::rename(&tmp, &out).is_err() {
            let _ = std::fs::remove_file(&tmp);
            if !out.exists() {
                return None;
            }
        }
    }
    used_covers.insert(file_name.to_string());
    Some(out.to_string_lossy().to_string())
}

fn cache_entry_valid(prev: &Track, ctx: &mut ScanContext) -> bool {
    if let Some(cover) = prev.cover_path.as_deref() {
        if !Path::new(cover).is_file() {
            return false;
        }
    }
    if prev.has_embedded_cover {
        return true;
    }
    let Some(parent) = Path::new(&prev.path).parent() else {
        return prev.folder_cover_path.is_none() && prev.cover_path.is_none();
    };
    let current = get_folder_cover(parent, ctx.folder_covers);
    match (current, prev.folder_cover_path.as_deref()) {
        (Some(cover), Some(cached_path)) => {
            cached_path == cover.path.to_string_lossy()
                && prev.folder_cover_mtime == cover.mtime
                && prev.folder_cover_size == cover.size
        }
        (None, None) => prev.cover_path.is_none(),
        _ => false,
    }
}

fn cleanup_unused_covers(cover_cache: &Path, used_covers: &HashSet<String>) {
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
}

fn scan_dir_inner<F>(
    root: &Path,
    cover_cache: &Path,
    previous: &[Track],
    cancel: &AtomicBool,
    mut on_progress: F,
) -> Result<ScanOutcome, String>
where
    F: FnMut(&ScanProgress),
{
    std::fs::create_dir_all(cover_cache).ok();
    let prev_by_path: HashMap<&str, &Track> = previous
        .iter()
        .map(|track| (track.path.as_str(), track))
        .collect();
    let mut folder_covers: HashMap<PathBuf, Option<FolderCover>> = HashMap::new();
    let mut audio_files: Vec<PathBuf> = Vec::new();
    let mut discovered = 0u32;
    let mut last_emit = Instant::now() - Duration::from_millis(100);

    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".to_string());
        }
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        if !is_audio_path(path) {
            continue;
        }
        audio_files.push(path.to_path_buf());
        discovered += 1;
        if last_emit.elapsed() >= Duration::from_millis(60) {
            on_progress(&ScanProgress {
                phase: "discovering".into(),
                done: discovered,
                total: 0,
                path: path.to_string_lossy().to_string(),
                added: 0,
                updated: 0,
                removed: 0,
                unchanged: 0,
            });
            last_emit = Instant::now();
        }
    }
    audio_files.sort();
    let total = audio_files.len() as u32;
    on_progress(&ScanProgress {
        phase: "scanning".into(),
        done: 0,
        total,
        path: String::new(),
        added: 0,
        updated: 0,
        removed: 0,
        unchanged: 0,
    });

    let mut tracks: Vec<Track> = Vec::with_capacity(audio_files.len());
    let mut used_covers: HashSet<String> = HashSet::new();
    let mut added = 0u32;
    let mut updated = 0u32;
    let mut unchanged = 0u32;
    last_emit = Instant::now() - Duration::from_millis(100);

    for (index, path) in audio_files.iter().enumerate() {
        if cancel.load(Ordering::SeqCst) {
            return Err("cancelled".to_string());
        }
        let path_str = path.to_string_lossy();
        let prev = prev_by_path.get(path_str.as_ref()).copied();
        let stamp = file_stamp(path);
        let can_reuse = match (prev, stamp) {
            (Some(prev), Some((mtime, size))) => {
                prev.file_mtime == mtime
                    && prev.file_size == size
                    && cache_entry_valid(prev, &mut ScanContext {
                        cover_cache,
                        used_covers: &mut used_covers,
                        folder_covers: &mut folder_covers,
                    })
            }
            _ => false,
        };

        if can_reuse {
            if let Some(prev) = prev {
                if let Some(cover) = prev.cover_path.as_deref() {
                    if let Some(name) = Path::new(cover).file_name().and_then(|n| n.to_str()) {
                        used_covers.insert(name.to_string());
                    }
                }
                tracks.push(prev.clone());
                unchanged += 1;
            }
        } else {
            let mut ctx = ScanContext {
                cover_cache,
                used_covers: &mut used_covers,
                folder_covers: &mut folder_covers,
            };
            if let Some(mut track) = read_track(path, &mut ctx) {
                // Record when a file was first discovered rather than its file
                // modification time, and keep that timestamp across rescans and
                // tag edits so "Recently Added" stays stable.
                track.added_secs = match prev {
                    Some(prev) => prev.added_secs,
                    None => SystemTime::now()
                        .duration_since(UNIX_EPOCH)
                        .map(|d| d.as_secs())
                        .unwrap_or(0),
                };
                if prev.is_some() {
                    updated += 1;
                } else {
                    added += 1;
                }
                tracks.push(track);
            }
        }

        let done = (index + 1) as u32;
        if done == total || last_emit.elapsed() >= Duration::from_millis(60) {
            on_progress(&ScanProgress {
                phase: "scanning".into(),
                done,
                total,
                path: path.to_string_lossy().to_string(),
                added,
                updated,
                removed: 0,
                unchanged,
            });
            last_emit = Instant::now();
        }
    }

    if cancel.load(Ordering::SeqCst) {
        return Err("cancelled".to_string());
    }

    let result_paths: HashSet<&str> = tracks.iter().map(|track| track.path.as_str()).collect();
    let removed = previous
        .iter()
        .filter(|track| !result_paths.contains(track.path.as_str()))
        .count() as u32;

    cleanup_unused_covers(cover_cache, &used_covers);
    sort_tracks(&mut tracks);

    on_progress(&ScanProgress {
        phase: "done".into(),
        done: total,
        total,
        path: String::new(),
        added,
        updated,
        removed,
        unchanged,
    });

    Ok(ScanOutcome { tracks })
}

/// Runs an incremental, cancellable scan. Returns an error if another scan is
/// already running or if the scan was cancelled through `cancel_scan`.
pub fn scan_dir_task<F>(
    root: &Path,
    cover_cache: &Path,
    previous: &[Track],
    on_progress: F,
) -> Result<ScanOutcome, String>
where
    F: FnMut(&ScanProgress),
{
    let _guard = ScanGuard::acquire()?;
    scan_dir_inner(root, cover_cache, previous, &SCAN_CANCEL, on_progress)
}

/// Lightweight fingerprint of all audio files and folder artwork under `root`.
/// Used by watch mode to notice additions, removals, renames, and edits.
pub fn snapshot(root: &Path) -> Vec<FileStamp> {
    let mut entries = Vec::new();
    for entry in WalkDir::new(root).into_iter().filter_map(|e| e.ok()) {
        if !entry.file_type().is_file() {
            continue;
        }
        let path = entry.path();
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if !is_audio_path(path) && folder_cover_rank(name).is_none() {
            continue;
        }
        if let Some((mtime, size)) = file_stamp(path) {
            entries.push(FileStamp {
                path: path.to_string_lossy().to_string(),
                mtime,
                size,
            });
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    entries
}

fn read_track(path: &Path, ctx: &mut ScanContext) -> Option<Track> {
    let (file_mtime, file_size) = file_stamp(path)?;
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
    let genres = tag.map(read_tag_genres).unwrap_or_default();
    let genre = genres.first().cloned();
    let year = tag.and_then(|t| t.year());
    let disc_number = tag.and_then(|t| t.disk());

    let id = format!("{:x}", hash_path(path.to_string_lossy().as_ref()));

    let added_secs = std::fs::metadata(path)
        .and_then(|m| m.modified())
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs())
        .unwrap_or(0);

    let mut cover_path = None;
    let mut has_embedded_cover = false;
    let mut folder_cover_path = None;
    let mut folder_cover_mtime = 0;
    let mut folder_cover_size = 0;

    if let Some(picture) = tag.and_then(|t| select_embedded_picture(t.pictures())) {
        let data = picture.data();
        if !data.is_empty() {
            let ext = cover_extension(data, picture.mime_type(), None);
            let file_name = format!("{id}-{:x}.{ext}", hash_bytes(data));
            if let Some(path) =
                write_cover_file(ctx.cover_cache, ctx.used_covers, &file_name, data)
            {
                cover_path = Some(path);
                has_embedded_cover = true;
            }
        }
    }

    if cover_path.is_none() {
        if let Some(parent) = path.parent() {
            if let Some(folder_cover) = get_folder_cover(parent, ctx.folder_covers) {
                if let Ok(data) = std::fs::read(&folder_cover.path) {
                    if !data.is_empty() {
                        let fallback_ext = folder_cover
                            .path
                            .extension()
                            .and_then(|e| e.to_str());
                        let ext = cover_extension(&data, None, fallback_ext);
                        let file_name = format!("folder-{:x}.{ext}", hash_bytes(&data));
                        if let Some(cached) = write_cover_file(
                            ctx.cover_cache,
                            ctx.used_covers,
                            &file_name,
                            &data,
                        ) {
                            cover_path = Some(cached);
                            folder_cover_path =
                                Some(folder_cover.path.to_string_lossy().to_string());
                            folder_cover_mtime = folder_cover.mtime;
                            folder_cover_size = folder_cover.size;
                        }
                    }
                }
            }
        }
    }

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
        genres,
        year,
        disc_number,
        file_mtime,
        file_size,
        has_embedded_cover,
        folder_cover_path,
        folder_cover_mtime,
        folder_cover_size,
    })
}

pub fn read_track_for_cache(path: &Path, cover_cache: &Path) -> Option<Track> {
    let mut used_covers = HashSet::new();
    let mut folder_covers = HashMap::new();
    let mut ctx = ScanContext {
        cover_cache,
        used_covers: &mut used_covers,
        folder_covers: &mut folder_covers,
    };
    read_track(path, &mut ctx)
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
    let genres = match &edit.genres {
        Some(list) => normalize_genres(list),
        None => match edit.genre.as_deref().and_then(set_text) {
            Some(v) => normalize_genres(&[v]),
            None => Vec::new(),
        },
    };
    write_tag_genres(tag, &genres);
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

    if edit.remove_cover || edit.cover_path.is_some() {
        while !tag.pictures().is_empty() {
            tag.remove_picture(0);
        }
    }
    if let Some(cover_path) = edit.cover_path.as_deref() {
        let (data, mime_type) = read_cover_image(cover_path)?;
        let picture = Picture::new_unchecked(
            PictureType::CoverFront,
            Some(mime_type),
            Some("Cover".to_string()),
            data,
        );
        tag.push_picture(picture);
    }

    tagged
        .save_to_path(file_path, WriteOptions::default())
        .map_err(|e| e.to_string())?;

    read_track_for_cache(file_path, cover_cache).ok_or_else(|| "failed to reload track".to_string())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_deduplicates_genres() {
        let genres = normalize_genres(&[
            "Rock; Alternative".to_string(),
            "rock".to_string(),
            " Pop/Rock ".to_string(),
            "Electronic\0House".to_string(),
        ]);
        assert_eq!(
            genres,
            vec![
                "Rock".to_string(),
                "Alternative".to_string(),
                "Pop/Rock".to_string(),
                "Electronic".to_string(),
                "House".to_string()
            ]
        );
    }

    #[test]
    fn writes_and_reads_multiple_genres() {
        let genres = vec!["Electronic".to_string(), "House".to_string()];

        let mut id3 = Tag::new(TagType::Id3v2);
        write_tag_genres(&mut id3, &genres);
        assert_eq!(
            id3.items()
                .filter(|item| item.key() == &ItemKey::Genre)
                .count(),
            1
        );
        assert_eq!(read_tag_genres(&id3), genres);

        let mut vorbis = Tag::new(TagType::VorbisComments);
        write_tag_genres(&mut vorbis, &genres);
        assert_eq!(
            vorbis
                .items()
                .filter(|item| item.key() == &ItemKey::Genre)
                .count(),
            2
        );
        assert_eq!(read_tag_genres(&vorbis), genres);
    }

    #[test]
    fn detects_artwork_extensions_from_bytes() {
        assert_eq!(
            cover_extension(&[0xFF, 0xD8, 0xFF, 0xE0], None, Some("png")),
            "jpg"
        );
        assert_eq!(
            cover_extension(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A], None, None),
            "png"
        );
        assert_eq!(cover_extension(b"GIF89a-rest", None, None), "gif");
        assert_eq!(cover_extension(b"RIFF\0\0\0\0WEBPdata", None, None), "webp");
        assert_eq!(cover_extension(&[1, 2, 3], Some(&MimeType::Png), None), "png");
        assert_eq!(cover_extension(&[1, 2, 3], None, Some("jpeg")), "jpg");
        assert_eq!(cover_extension(&[1, 2, 3], None, None), "jpg");
    }

    #[test]
    fn reads_cover_images_and_rejects_unknown_formats() {
        let unique = format!(
            "lokalmusic-cover-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let base = std::env::temp_dir().join(unique);
        std::fs::create_dir_all(&base).unwrap();
        let png = base.join("cover.png");
        let png_bytes: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3];
        std::fs::write(&png, png_bytes).unwrap();
        let (bytes, mime) = read_cover_image(png.to_str().unwrap()).unwrap();
        assert_eq!(bytes, png_bytes);
        assert_eq!(mime, MimeType::Png);

        let not_image = base.join("cover.png.txt");
        std::fs::write(&not_image, b"not an image").unwrap();
        assert!(read_cover_image(not_image.to_str().unwrap()).is_err());
        assert!(read_cover_image(base.to_str().unwrap()).is_err());
        std::fs::remove_dir_all(&base).unwrap();
    }

    fn write_test_wav(path: &Path) {
        let sample_rate = 44100u32;
        let data_len = 200u32;
        let mut bytes = Vec::new();
        bytes.extend_from_slice(b"RIFF");
        bytes.extend_from_slice(&(36 + data_len).to_le_bytes());
        bytes.extend_from_slice(b"WAVE");
        bytes.extend_from_slice(b"fmt ");
        bytes.extend_from_slice(&16u32.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&1u16.to_le_bytes());
        bytes.extend_from_slice(&sample_rate.to_le_bytes());
        bytes.extend_from_slice(&(sample_rate * 2).to_le_bytes());
        bytes.extend_from_slice(&2u16.to_le_bytes());
        bytes.extend_from_slice(&16u16.to_le_bytes());
        bytes.extend_from_slice(b"data");
        bytes.extend_from_slice(&data_len.to_le_bytes());
        bytes.resize(44 + data_len as usize, 0);
        std::fs::write(path, bytes).unwrap();
    }

    #[test]
    fn incremental_scan_uses_folder_art_and_proper_extension() {
        let unique = format!(
            "lokalmusic-scan-test-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let base = std::env::temp_dir().join(unique);
        let music = base.join("music");
        let covers = base.join("covers");
        std::fs::create_dir_all(&music).unwrap();
        write_test_wav(&music.join("song.wav"));
        let png: &[u8] = &[
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 1, 2, 3, 4,
        ];
        let png2: &[u8] = &[
            0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 9, 8, 7, 6, 5,
        ];
        std::fs::write(music.join("cover.jpg"), png).unwrap();

        let cancel = AtomicBool::new(false);
        let mut last_progress = None;
        let first = scan_dir_inner(&music, &covers, &[], &cancel, |p| {
            if p.phase == "done" {
                last_progress = Some(p.clone());
            }
        })
        .unwrap();
        assert_eq!(first.tracks.len(), 1);
        let track = &first.tracks[0];
        assert_eq!(track.folder_cover_path.as_deref(), Some(music.join("cover.jpg").to_str().unwrap()));
        let cover = track.cover_path.clone().unwrap();
        assert!(cover.ends_with(".png"));
        assert!(Path::new(&cover).is_file());
        let progress = last_progress.unwrap();
        assert_eq!((progress.added, progress.updated, progress.removed, progress.unchanged), (1, 0, 0, 0));

        let mut last_progress = None;
        let second = scan_dir_inner(&music, &covers, &first.tracks, &cancel, |p| {
            if p.phase == "done" {
                last_progress = Some(p.clone());
            }
        })
        .unwrap();
        let progress = last_progress.unwrap();
        assert_eq!((progress.added, progress.updated, progress.removed, progress.unchanged), (0, 0, 0, 1));
        assert_eq!(second.tracks[0].cover_path.as_deref(), Some(cover.as_str()));

        std::fs::write(music.join("cover.jpg"), png2).unwrap();
        let mut last_progress = None;
        let third = scan_dir_inner(&music, &covers, &second.tracks, &cancel, |p| {
            if p.phase == "done" {
                last_progress = Some(p.clone());
            }
        })
        .unwrap();
        let progress = last_progress.unwrap();
        assert_eq!((progress.added, progress.updated, progress.removed, progress.unchanged), (0, 1, 0, 0));
        let new_cover = third.tracks[0].cover_path.clone().unwrap();
        assert_ne!(new_cover, cover);
        assert!(new_cover.ends_with(".png"));
        assert!(!Path::new(&cover).exists());

        std::fs::remove_file(music.join("song.wav")).unwrap();
        let mut last_progress = None;
        let fourth = scan_dir_inner(&music, &covers, &third.tracks, &cancel, |p| {
            if p.phase == "done" {
                last_progress = Some(p.clone());
            }
        })
        .unwrap();
        let progress = last_progress.unwrap();
        assert!(fourth.tracks.is_empty());
        assert_eq!((progress.added, progress.updated, progress.removed, progress.unchanged), (0, 0, 1, 0));
        let _ = std::fs::remove_dir_all(&base);
    }

    #[test]
    fn ranks_folder_cover_candidates() {
        assert_eq!(folder_cover_rank("cover.jpg"), Some((0, 0)));
        assert_eq!(folder_cover_rank("Folder.PNG"), Some((1, 2)));
        assert_eq!(folder_cover_rank("cover.txt"), None);
        assert_eq!(folder_cover_rank("random.jpg"), None);
    }

    fn test_track(id: &str, artist: &str, album_artist: Option<&str>, album: &str, disc: Option<u32>, track: Option<u32>) -> Track {
        Track {
            id: id.to_string(),
            path: format!("/music/{id}.flac"),
            title: id.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            track_number: track,
            duration_secs: 0,
            bitrate_kbps: None,
            sample_rate_hz: None,
            bit_depth: None,
            cover_path: None,
            added_secs: 0,
            album_artist: album_artist.map(str::to_string),
            genre: None,
            genres: Vec::new(),
            year: None,
            disc_number: disc,
            file_mtime: 0,
            file_size: 0,
            has_embedded_cover: false,
            folder_cover_path: None,
            folder_cover_mtime: 0,
            folder_cover_size: 0,
        }
    }

    #[test]
    fn orders_multi_disc_albums_by_disc_then_track() {
        let mut tracks = vec![
            test_track("d2t1", "Artist", None, "Album", Some(2), Some(1)),
            test_track("d1t2", "Artist", None, "Album", Some(1), Some(2)),
            test_track("d1t1", "Artist", None, "Album", None, Some(1)),
            test_track("d2t2", "Artist", None, "Album", Some(2), Some(2)),
        ];
        tracks.sort_by(compare_tracks);
        let order: Vec<&str> = tracks.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(order, vec!["d1t1", "d1t2", "d2t1", "d2t2"]);
    }

    #[test]
    fn groups_compilation_tracks_under_album_artist() {
        let mut tracks = vec![
            test_track("b", "Artist B", Some("Various Artists"), "Compilation", Some(1), Some(2)),
            test_track("a", "Artist A", Some("Various Artists"), "Compilation", Some(1), Some(1)),
        ];
        tracks.sort_by(compare_tracks);
        let order: Vec<&str> = tracks.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(order, vec!["a", "b"]);
        assert_eq!(track_album_artist(&tracks[0]), "Various Artists");
    }

    #[test]
    fn infers_folder_compilations_when_album_artist_is_missing() {
        let mut tracks = vec![
            test_track("b", "Artist B", None, "Compilation", Some(2), Some(1)),
            test_track("a", "Artist A", None, "Compilation", Some(1), Some(2)),
            test_track("c", "Artist C", None, "Compilation", Some(1), Some(1)),
        ];
        sort_tracks(&mut tracks);
        let order: Vec<&str> = tracks.iter().map(|track| track.id.as_str()).collect();
        assert_eq!(order, vec!["c", "a", "b"]);
    }

    #[test]
    fn does_not_infer_compilation_across_different_folders() {
        let mut first = test_track("a", "Artist A", None, "Shared Title", Some(1), Some(1));
        first.path = "/music/Album A/01.flac".into();
        let mut second = test_track("b", "Artist B", None, "Shared Title", Some(1), Some(1));
        second.path = "/music/Album B/01.flac".into();
        let inferred = infer_album_artists(&[first, second]);
        assert!(inferred.is_empty());
    }
}

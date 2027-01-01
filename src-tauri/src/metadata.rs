use lofty::config::WriteOptions;
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::Tag;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};
use crate::library::{normalize_genres, read_tag_genres, write_tag_genres};

const DEEZER_API: &str = "https://api.deezer.com";
/// Deezer asks clients to stay within 10 requests per second.
const REQUEST_SPACING_MS: u64 = 150;

static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static PENDING: OnceLock<Mutex<Option<PendingAnalysis>>> = OnceLock::new();

#[derive(Deserialize)]
pub struct MetadataTrackInput {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    #[serde(default)]
    pub album_artist: Option<String>,
    #[serde(default)]
    pub genre: Option<String>,
    #[serde(default)]
    pub genres: Option<Vec<String>>,
    #[serde(default)]
    pub year: Option<u32>,
}

#[derive(Serialize, Clone)]
pub struct MetadataProposal {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub current_genres: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub current_year: Option<u32>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub proposed_genres: Vec<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub proposed_year: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_artist: Option<String>,
    pub confidence: u8,
    pub found: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

#[derive(Serialize)]
pub struct MetadataAnalysisResult {
    pub total: u32,
    pub matched: u32,
    pub unmatched: u32,
    pub with_genre: u32,
    pub with_year: u32,
    pub proposals: Vec<MetadataProposal>,
}

#[derive(Serialize)]
pub struct MetadataLookupPreview {
    pub genres: Vec<String>,
    pub year: Option<u32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_title: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub matched_artist: Option<String>,
    pub confidence: u8,
    pub found: bool,
}

#[derive(Serialize, Clone)]
pub struct MetadataApplyFailure {
    pub path: String,
    pub title: String,
    pub error: String,
}

pub struct MetadataApplyOutcome {
    pub total: u32,
    pub updated: u32,
    pub unchanged: u32,
    pub failed: u32,
    pub failures: Vec<MetadataApplyFailure>,
    pub updated_paths: Vec<String>,
}

#[derive(Serialize, Clone)]
pub struct MetadataProgress {
    pub phase: String,
    pub done: u32,
    pub total: u32,
    pub title: String,
}

#[derive(Clone)]
struct PendingProposal {
    path: String,
    title: String,
    genres: Vec<String>,
    year: Option<u32>,
}

struct PendingAnalysis {
    tracks: Vec<PendingProposal>,
}

fn pending_lock() -> &'static Mutex<Option<PendingAnalysis>> {
    PENDING.get_or_init(|| Mutex::new(None))
}

struct BusyGuard;

impl BusyGuard {
    fn acquire() -> Result<Self, String> {
        if BUSY.swap(true, Ordering::SeqCst) {
            return Err("Metadata enrichment is already running".to_string());
        }
        Ok(Self)
    }
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        BUSY.store(false, Ordering::SeqCst);
    }
}

pub fn cancel_analysis() {
    CANCEL.store(true, Ordering::SeqCst);
}

pub fn discard_analysis() {
    *pending_lock().lock().unwrap_or_else(|e| e.into_inner()) = None;
}

fn emit_progress(app: &AppHandle, phase: &str, done: u32, total: u32, title: &str) {
    let _ = app.emit(
        "metadata:progress",
        MetadataProgress {
            phase: phase.to_string(),
            done,
            total,
            title: title.to_string(),
        },
    );
}

#[derive(Clone)]
struct AlbumInfo {
    genres: Vec<String>,
    year: Option<u32>,
}

#[derive(Clone)]
struct Resolved {
    genres: Vec<String>,
    year: Option<u32>,
    matched_title: String,
    matched_artist: String,
    confidence: u8,
}

enum FetchError {
    Cancelled,
    Failed(String),
}

impl FetchError {
    fn failed(message: impl Into<String>) -> Self {
        Self::Failed(message.into())
    }
}

struct TrackGroup {
    artist: String,
    album: String,
    indices: Vec<usize>,
}

fn is_unknown(value: &str) -> bool {
    let lower = value.trim().to_lowercase();
    lower.is_empty()
        || lower == "unknown"
        || lower == "unknown artist"
        || lower == "unknown album"
        || lower == "untitled"
        || lower == "untitled album"
}

fn normalize_text(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    let mut previous_space = false;
    for ch in value.chars().flat_map(char::to_lowercase) {
        if ch.is_alphanumeric() {
            out.push(ch);
            previous_space = false;
        } else if !previous_space && !out.is_empty() {
            out.push(' ');
            previous_space = true;
        }
    }
    out.trim_end().to_string()
}

/// Normalized title with parenthetical edition info and common suffixes removed.
fn base_text(value: &str) -> String {
    let mut base = value;
    if let Some(index) = base.find(['(', '[']) {
        base = &base[..index];
    }
    let mut normalized = normalize_text(base);
    if normalized.is_empty() {
        return normalize_text(value);
    }
    for suffix in [
        " single",
        " ep",
        " album",
        " deluxe",
        " deluxe edition",
        " remastered",
    ] {
        if let Some(stripped) = normalized.strip_suffix(suffix) {
            if !stripped.trim().is_empty() {
                normalized = stripped.trim().to_string();
                break;
            }
        }
    }
    normalized
}

fn token_set(value: &str) -> HashSet<String> {
    value.split_whitespace().map(|s| s.to_string()).collect()
}

/// 0.0 to 1.0 similarity that tolerates punctuation and edition suffixes.
fn text_similarity(input: &str, candidate: &str) -> f64 {
    let input_full = normalize_text(input);
    let candidate_full = normalize_text(candidate);
    if input_full.is_empty() || candidate_full.is_empty() {
        return 0.0;
    }
    if input_full == candidate_full {
        return 1.0;
    }
    let input_base = base_text(input);
    let candidate_base = base_text(candidate);
    if !input_base.is_empty() && input_base == candidate_base {
        return 0.92;
    }

    let sets = [
        (token_set(&input_full), token_set(&candidate_full), 1.0),
        (token_set(&input_base), token_set(&candidate_base), 0.9),
    ];
    let mut best = 0.0f64;
    for (a, b, scale) in sets {
        if a.is_empty() || b.is_empty() {
            continue;
        }
        let intersection = a.intersection(&b).count() as f64;
        let union = a.union(&b).count() as f64;
        if union > 0.0 {
            best = best.max((intersection / union) * scale);
        }
    }
    best
}

fn combined_score(title_similarity: f64, artist_similarity: f64) -> f64 {
    0.65 * title_similarity + 0.35 * artist_similarity
}

fn is_confident(title_similarity: f64, artist_similarity: f64, combined: f64) -> bool {
    title_similarity >= 0.55 && artist_similarity >= 0.45 && combined >= 0.65
}

fn extract_year(date: Option<&str>) -> Option<u32> {
    let year = date?.trim().get(..4)?.parse::<u32>().ok()?;
    (1000..=2100).contains(&year).then_some(year)
}

fn extract_genres(genres: Option<&GenreList>) -> Vec<String> {
    let Some(list) = genres else {
        return Vec::new();
    };
    let names: Vec<String> = list
        .data
        .iter()
        .filter_map(|genre| {
            let name = genre.name.as_deref()?.trim();
            if name.is_empty() || name.eq_ignore_ascii_case("all") {
                None
            } else {
                Some(name.to_string())
            }
        })
        .collect();
    normalize_genres(&names)
}

fn current_genres(genre: Option<&str>, genres: Option<&[String]>) -> Vec<String> {
    if let Some(list) = genres {
        return normalize_genres(list);
    }
    match genre {
        Some(value) => normalize_genres(&[value.to_string()]),
        None => Vec::new(),
    }
}

fn genres_equal(a: &[String], b: &[String]) -> bool {
    a.len() == b.len()
        && a.iter()
            .zip(b.iter())
            .all(|(left, right)| left.trim().eq_ignore_ascii_case(right.trim()))
}

#[derive(Deserialize)]
struct AlbumSearchResponse {
    #[serde(default)]
    data: Vec<AlbumSearchItem>,
}

#[derive(Deserialize)]
struct AlbumSearchItem {
    id: u64,
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: Option<Named>,
    #[serde(default)]
    nb_tracks: Option<u32>,
}

#[derive(Deserialize, Clone)]
struct Named {
    #[serde(default)]
    name: String,
}

#[derive(Deserialize)]
struct TrackSearchResponse {
    #[serde(default)]
    data: Vec<TrackSearchItem>,
}

#[derive(Deserialize)]
struct TrackSearchItem {
    #[serde(default)]
    title: String,
    #[serde(default)]
    artist: Option<Named>,
    #[serde(default)]
    album: Option<AlbumRef>,
}

#[derive(Deserialize, Clone)]
struct AlbumRef {
    id: u64,
}

#[derive(Deserialize)]
struct GenreList {
    #[serde(default)]
    data: Vec<GenreItem>,
}

#[derive(Deserialize)]
struct GenreItem {
    #[serde(default)]
    name: Option<String>,
}

#[derive(Deserialize)]
struct AlbumDetail {
    #[serde(default)]
    release_date: Option<String>,
    #[serde(default)]
    genres: Option<GenreList>,
}

fn sanitize_query_value(value: &str) -> String {
    value
        .replace('"', " ")
        .replace(['\n', '\r', '\t'], " ")
        .trim()
        .to_string()
}

fn encode_component(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(byte as char);
            }
            _ => {
                out.push_str(&format!("%{:02X}", byte));
            }
        }
    }
    out
}

fn catalog_client() -> Result<reqwest::Client, String> {
    reqwest::Client::builder()
        .user_agent(concat!(
            "LokalMusic/",
            env!("CARGO_PKG_VERSION"),
            " (https://github.com/imbadwithnamestoo/lokal)"
        ))
        .timeout(Duration::from_secs(20))
        .build()
        .map_err(|e| e.to_string())
}

async fn get_json<T: for<'de> Deserialize<'de>>(
    client: &reqwest::Client,
    url: &str,
    cancel: &AtomicBool,
) -> Result<T, FetchError> {
    if cancel.load(Ordering::SeqCst) {
        return Err(FetchError::Cancelled);
    }
    let response = client
        .get(url)
        .send()
        .await
        .map_err(|e| FetchError::failed(format!("network error: {e}")))?;
    let status = response.status();
    let body = response
        .text()
        .await
        .map_err(|e| FetchError::failed(format!("could not read response: {e}")))?;
    tokio::time::sleep(Duration::from_millis(REQUEST_SPACING_MS)).await;
    if !status.is_success() {
        return Err(FetchError::failed(format!(
            "catalog request failed ({status})"
        )));
    }
    let value: serde_json::Value = serde_json::from_str(&body)
        .map_err(|e| FetchError::failed(format!("unexpected catalog response: {e}")))?;
    if let Some(error) = value.get("error") {
        let message = error
            .get("message")
            .and_then(|v| v.as_str())
            .unwrap_or("catalog request was rejected");
        return Err(FetchError::failed(message.to_string()));
    }
    serde_json::from_value(value)
        .map_err(|e| FetchError::failed(format!("unexpected catalog data: {e}")))
}

async fn fetch_album_info(
    client: &reqwest::Client,
    cache: &mut HashMap<u64, Option<AlbumInfo>>,
    album_id: u64,
    cancel: &AtomicBool,
) -> Result<Option<AlbumInfo>, FetchError> {
    if let Some(cached) = cache.get(&album_id) {
        return Ok(cached.clone());
    }
    let url = format!("{DEEZER_API}/album/{album_id}");
    let detail: AlbumDetail = get_json(client, &url, cancel).await?;
    let info = AlbumInfo {
        genres: extract_genres(detail.genres.as_ref()),
        year: extract_year(detail.release_date.as_deref()),
    };
    let result = (!info.genres.is_empty() || info.year.is_some()).then_some(info);
    cache.insert(album_id, result.clone());
    Ok(result)
}

async fn lookup_album(
    client: &reqwest::Client,
    cache: &mut HashMap<u64, Option<AlbumInfo>>,
    artist: &str,
    album: &str,
    cancel: &AtomicBool,
) -> Result<Option<Resolved>, FetchError> {
    let query = format!(
        "artist:\"{}\" album:\"{}\"",
        sanitize_query_value(artist),
        sanitize_query_value(album)
    );
    let url = format!(
        "{DEEZER_API}/search/album?q={}&limit=5",
        encode_component(&query)
    );
    let response: AlbumSearchResponse = get_json(client, &url, cancel).await?;

    let mut best: Option<(u64, String, String, u8, f64)> = None;
    for item in response.data {
        let candidate_artist = item
            .artist
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let title_similarity = text_similarity(album, &item.title);
        let artist_similarity = text_similarity(artist, &candidate_artist);
        let combined = combined_score(title_similarity, artist_similarity);
        if !is_confident(title_similarity, artist_similarity, combined) {
            continue;
        }
        // Prefer a release whose track count is not wildly different, as a mild tie-breaker.
        let track_bonus = match item.nb_tracks {
            Some(count) if count > 0 && count <= 60 => 0.001,
            _ => 0.0,
        };
        let score = combined + track_bonus;
        if best.as_ref().map(|b| score > b.4).unwrap_or(true) {
            best = Some((
                item.id,
                item.title,
                candidate_artist,
                (combined * 100.0).round().clamp(0.0, 100.0) as u8,
                score,
            ));
        }
    }

    let Some((album_id, matched_title, matched_artist, confidence, _)) = best else {
        return Ok(None);
    };
    let Some(info) = fetch_album_info(client, cache, album_id, cancel).await? else {
        return Ok(None);
    };
    Ok(Some(Resolved {
        genres: info.genres,
        year: info.year,
        matched_title,
        matched_artist,
        confidence,
    }))
}

async fn lookup_track(
    client: &reqwest::Client,
    cache: &mut HashMap<u64, Option<AlbumInfo>>,
    title: &str,
    artist: &str,
    cancel: &AtomicBool,
) -> Result<Option<Resolved>, FetchError> {
    let query = format!(
        "track:\"{}\" artist:\"{}\"",
        sanitize_query_value(title),
        sanitize_query_value(artist)
    );
    let url = format!("{DEEZER_API}/search?q={}&limit=3", encode_component(&query));
    let response: TrackSearchResponse = get_json(client, &url, cancel).await?;

    let mut best: Option<(Option<u64>, String, String, u8, f64)> = None;
    for item in response.data {
        let candidate_artist = item
            .artist
            .as_ref()
            .map(|a| a.name.clone())
            .unwrap_or_default();
        let title_similarity = text_similarity(title, &item.title);
        let artist_similarity = text_similarity(artist, &candidate_artist);
        let combined = combined_score(title_similarity, artist_similarity);
        if title_similarity < 0.6 || artist_similarity < 0.45 || combined < 0.68 {
            continue;
        }
        if best.as_ref().map(|b| combined > b.4).unwrap_or(true) {
            best = Some((
                item.album.as_ref().map(|a| a.id),
                item.title,
                candidate_artist,
                (combined * 100.0).round().clamp(0.0, 100.0) as u8,
                combined,
            ));
        }
    }

    let Some((album_id, matched_title, matched_artist, confidence, _)) = best else {
        return Ok(None);
    };
    let Some(album_id) = album_id else {
        return Ok(None);
    };
    let Some(info) = fetch_album_info(client, cache, album_id, cancel).await? else {
        return Ok(None);
    };
    Ok(Some(Resolved {
        genres: info.genres,
        year: info.year,
        matched_title,
        matched_artist,
        confidence,
    }))
}

/// Looks up genres and release year for a single track/album in the catalog.
pub async fn lookup_preview(
    title: String,
    artist: String,
    album: String,
    album_artist: Option<String>,
) -> Result<MetadataLookupPreview, String> {
    let client = catalog_client()?;
    let cancel = AtomicBool::new(false);
    let mut cache = HashMap::new();

    let title = title.trim();
    let artist = artist.trim();
    let album = album.trim();
    let lookup_artist = album_artist
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .unwrap_or(artist);

    let mut resolved: Option<Resolved> = None;
    let mut lookup_error: Option<String> = None;

    if !is_unknown(lookup_artist) && !is_unknown(album) {
        match lookup_album(&client, &mut cache, lookup_artist, album, &cancel).await {
            Ok(found) => resolved = found,
            Err(FetchError::Cancelled) => return Err("cancelled".to_string()),
            Err(FetchError::Failed(message)) => lookup_error = Some(message),
        }
    }

    if resolved.is_none() && !is_unknown(title) && !is_unknown(artist) {
        match lookup_track(&client, &mut cache, title, artist, &cancel).await {
            Ok(Some(found)) => {
                resolved = Some(found);
                lookup_error = None;
            }
            Ok(None) => {}
            Err(FetchError::Cancelled) => return Err("cancelled".to_string()),
            Err(FetchError::Failed(message)) => {
                if lookup_error.is_none() {
                    lookup_error = Some(message);
                }
            }
        }
    }

    if let Some(found) = resolved {
        let available = !found.genres.is_empty() || found.year.is_some();
        return Ok(MetadataLookupPreview {
            genres: found.genres,
            year: found.year,
            matched_title: Some(found.matched_title),
            matched_artist: Some(found.matched_artist),
            confidence: found.confidence,
            found: available,
        });
    }

    if let Some(message) = lookup_error {
        return Err(message);
    }

    Ok(MetadataLookupPreview {
        genres: Vec::new(),
        year: None,
        matched_title: None,
        matched_artist: None,
        confidence: 0,
        found: false,
    })
}

pub async fn analyze(
    app: &AppHandle,
    inputs: Vec<MetadataTrackInput>,
) -> Result<MetadataAnalysisResult, String> {
    let _guard = BusyGuard::acquire()?;
    CANCEL.store(false, Ordering::SeqCst);
    *pending_lock().lock().unwrap_or_else(|e| e.into_inner()) = None;

    let total = inputs.len() as u32;
    if total == 0 {
        return Ok(MetadataAnalysisResult {
            total: 0,
            matched: 0,
            unmatched: 0,
            with_genre: 0,
            with_year: 0,
            proposals: Vec::new(),
        });
    }

    // Group by album so an album only needs one catalog lookup.
    let mut group_index: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<TrackGroup> = Vec::new();
    for (i, track) in inputs.iter().enumerate() {
        let album = track.album.trim().to_string();
        let artist = track
            .album_artist
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(track.artist.trim())
            .to_string();
        let key = if is_unknown(&album) {
            format!("track:{}", i)
        } else {
            format!(
                "{}\u{1f}{}",
                normalize_text(&artist),
                normalize_text(&album)
            )
        };
        let group = match group_index.get(&key) {
            Some(&idx) => idx,
            None => {
                let idx = groups.len();
                group_index.insert(key, idx);
                groups.push(TrackGroup {
                    artist,
                    album,
                    indices: Vec::new(),
                });
                idx
            }
        };
        groups[group].indices.push(i);
    }

    let client = catalog_client()?;

    let mut proposals: Vec<Option<MetadataProposal>> = (0..inputs.len()).map(|_| None).collect();
    let mut album_cache: HashMap<u64, Option<AlbumInfo>> = HashMap::new();
    let mut done = 0u32;
    emit_progress(app, "analyze", 0, total, "");

    for group in groups {
        if CANCEL.load(Ordering::SeqCst) {
            return Err("cancelled".to_string());
        }
        let group_title = if group.album.is_empty() {
            group.artist.clone()
        } else {
            format!("{} — {}", group.album, group.artist)
        };

        let mut resolved: Option<Resolved> = None;
        let mut group_error: Option<String> = None;

        if !is_unknown(&group.artist) && !is_unknown(&group.album) {
            match lookup_album(
                &client,
                &mut album_cache,
                &group.artist,
                &group.album,
                &CANCEL,
            )
            .await
            {
                Ok(found) => resolved = found,
                Err(FetchError::Cancelled) => return Err("cancelled".to_string()),
                Err(FetchError::Failed(message)) => group_error = Some(message),
            }
        }

        for &idx in &group.indices {
            let track = &inputs[idx];
            let mut track_resolved = resolved.clone();
            let mut track_error = group_error.clone();

            // Fall back to a track lookup when the album could not be matched.
            if track_resolved.is_none() && !is_unknown(&track.title) && !is_unknown(&track.artist) {
                match lookup_track(
                    &client,
                    &mut album_cache,
                    &track.title,
                    &track.artist,
                    &CANCEL,
                )
                .await
                {
                    Ok(found) => {
                        if let Some(value) = found {
                            track_resolved = Some(value);
                            track_error = None;
                        }
                    }
                    Err(FetchError::Cancelled) => return Err("cancelled".to_string()),
                    Err(FetchError::Failed(message)) => {
                        if track_error.is_none() {
                            track_error = Some(message);
                        }
                    }
                }
            }

            let current_genres =
                current_genres(track.genre.as_deref(), track.genres.as_deref());
            let current_year = track.year.filter(|&y| y > 0);

            let (
                proposed_genres,
                proposed_year,
                matched_title,
                matched_artist,
                confidence,
                found,
            ) = match track_resolved {
                Some(value) => {
                    let found = !value.genres.is_empty() || value.year.is_some();
                    (
                        value.genres,
                        value.year,
                        Some(value.matched_title),
                        Some(value.matched_artist),
                        value.confidence,
                        found,
                    )
                }
                None => (Vec::new(), None, None, None, 0, false),
            };

            proposals[idx] = Some(MetadataProposal {
                path: track.path.clone(),
                title: track.title.clone(),
                artist: track.artist.clone(),
                album: track.album.clone(),
                current_genres,
                current_year,
                proposed_genres,
                proposed_year,
                matched_title,
                matched_artist,
                confidence,
                found,
                error: track_error,
            });
            done += 1;
        }
        emit_progress(app, "analyze", done, total, &group_title);
    }

    if CANCEL.load(Ordering::SeqCst) {
        return Err("cancelled".to_string());
    }

    let proposals: Vec<MetadataProposal> = proposals.into_iter().flatten().collect();
    let mut matched = 0u32;
    let mut with_genre = 0u32;
    let mut with_year = 0u32;
    let mut pending_tracks = Vec::new();
    for proposal in &proposals {
        if proposal.found {
            matched += 1;
        }
        if !proposal.proposed_genres.is_empty() {
            with_genre += 1;
        }
        if proposal.proposed_year.is_some() {
            with_year += 1;
        }
        if !proposal.proposed_genres.is_empty() || proposal.proposed_year.is_some() {
            pending_tracks.push(PendingProposal {
                path: proposal.path.clone(),
                title: proposal.title.clone(),
                genres: proposal.proposed_genres.clone(),
                year: proposal.proposed_year,
            });
        }
    }

    *pending_lock().lock().unwrap_or_else(|e| e.into_inner()) = Some(PendingAnalysis {
        tracks: pending_tracks,
    });
    emit_progress(app, "analyze", total, total, "");

    Ok(MetadataAnalysisResult {
        total,
        matched,
        unmatched: total.saturating_sub(matched),
        with_genre,
        with_year,
        proposals,
    })
}

fn worker_count(max_workers: usize) -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(max_workers.max(1))
        .max(1)
}

pub fn apply(app: &AppHandle, overwrite_existing: bool) -> Result<MetadataApplyOutcome, String> {
    let _guard = BusyGuard::acquire()?;
    let pending = pending_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .ok_or_else(|| "No metadata results to apply".to_string())?;

    let total = pending.tracks.len() as u32;
    let updated = AtomicU32::new(0);
    let unchanged = AtomicU32::new(0);
    let failed = AtomicU32::new(0);
    let failures: Mutex<Vec<MetadataApplyFailure>> = Mutex::new(Vec::new());
    let updated_paths: Mutex<Vec<String>> = Mutex::new(Vec::new());
    let next_track = AtomicUsize::new(0);
    let done = AtomicU32::new(0);
    let workers = worker_count(total as usize);
    let tracks_ref = &pending.tracks;
    emit_progress(app, "apply", 0, total, "");

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let index = next_track.fetch_add(1, Ordering::Relaxed);
                    let Some(track) = tracks_ref.get(index) else {
                        break;
                    };
                    match write_proposal(track, overwrite_existing) {
                        Ok(true) => {
                            updated.fetch_add(1, Ordering::Relaxed);
                            updated_paths
                                .lock()
                                .unwrap_or_else(|e| e.into_inner())
                                .push(track.path.clone());
                        }
                        Ok(false) => {
                            unchanged.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(error) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            failures.lock().unwrap_or_else(|e| e.into_inner()).push(
                                MetadataApplyFailure {
                                    path: track.path.clone(),
                                    title: track.title.clone(),
                                    error,
                                },
                            );
                        }
                    }
                    let progress = done.fetch_add(1, Ordering::Relaxed) + 1;
                    emit_progress(app, "apply", progress, total, &track.title);
                }
            });
        }
    });

    let mut failures = failures.into_inner().unwrap_or_else(|e| e.into_inner());
    failures.sort_by(|a, b| a.path.cmp(&b.path));
    let mut updated_paths = updated_paths
        .into_inner()
        .unwrap_or_else(|e| e.into_inner());
    updated_paths.sort();
    emit_progress(app, "apply", total, total, "");

    Ok(MetadataApplyOutcome {
        total,
        updated: updated.load(Ordering::Relaxed),
        unchanged: unchanged.load(Ordering::Relaxed),
        failed: failed.load(Ordering::Relaxed),
        failures,
        updated_paths,
    })
}

/// Returns `Ok(true)` when the file was changed, `Ok(false)` when no update was needed.
fn write_proposal(track: &PendingProposal, overwrite_existing: bool) -> Result<bool, String> {
    let path = Path::new(&track.path);
    let mut tagged = Probe::open(path)
        .and_then(|p| p.read())
        .map_err(|e| e.to_string())?;

    let tag_type = tagged.primary_tag_type();
    let tag = if let Some(tag) = tagged.primary_tag_mut() {
        tag
    } else {
        tagged.insert_tag(Tag::new(tag_type));
        tagged
            .primary_tag_mut()
            .ok_or_else(|| "file format does not support tags".to_string())?
    };

    let mut changed = false;

    let proposed_genres = normalize_genres(&track.genres);
    if !proposed_genres.is_empty() {
        let current = read_tag_genres(tag);
        let can_write = overwrite_existing || current.is_empty();
        if can_write && !genres_equal(&current, &proposed_genres) {
            write_tag_genres(tag, &proposed_genres);
            changed = true;
        }
    }

    if let Some(year) = track.year.filter(|&y| y > 0) {
        let current = tag.year().filter(|&y| y > 0);
        let can_write = overwrite_existing || current.is_none();
        if can_write && current != Some(year) {
            tag.set_year(year);
            changed = true;
        }
    }

    if changed {
        tagged
            .save_to_path(path, WriteOptions::default())
            .map_err(|e| e.to_string())?;
    }
    Ok(changed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_and_matches_edition_titles() {
        assert_eq!(
            normalize_text("  Daft Punk — Discovery! "),
            "daft punk discovery"
        );
        assert!(text_similarity("Discovery", "Discovery (Deluxe Edition)") > 0.9);
        assert!(text_similarity("Dark Side of the Moon", "The Dark Side of the Moon") > 0.8);
        assert!(text_similarity("Discovery", "Homework") < 0.2);
    }

    #[test]
    fn confidence_rejects_wrong_titles_and_artists() {
        let title = text_similarity("Discovery", "Discovery");
        let artist = text_similarity("Daft Punk", "Daft Punk");
        let combined = combined_score(title, artist);
        assert!(is_confident(title, artist, combined));

        let wrong_title = text_similarity("Discovery", "Homework");
        let combined = combined_score(wrong_title, artist);
        assert!(!is_confident(wrong_title, artist, combined));

        let wrong_artist = text_similarity("Daft Punk", "Electric Light Orchestra");
        let combined = combined_score(title, wrong_artist);
        assert!(!is_confident(title, wrong_artist, combined));
    }

    #[test]
    fn parses_year_and_extracts_all_real_genres() {
        assert_eq!(extract_year(Some("2001-03-07")), Some(2001));
        assert_eq!(extract_year(Some("0000-00-00")), None);
        assert_eq!(extract_year(Some("not-a-date")), None);
        assert_eq!(extract_year(None), None);

        let genres = GenreList {
            data: vec![
                GenreItem {
                    name: Some("All".to_string()),
                },
                GenreItem {
                    name: Some("Electro".to_string()),
                },
                GenreItem {
                    name: Some("House".to_string()),
                },
                GenreItem {
                    name: Some("electro".to_string()),
                },
            ],
        };
        assert_eq!(
            extract_genres(Some(&genres)),
            vec!["Electro".to_string(), "House".to_string()]
        );
        assert!(extract_genres(None).is_empty());
    }
}

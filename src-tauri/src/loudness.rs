use lofty::config::WriteOptions;
use lofty::file::{FileType, TaggedFileExt};
use lofty::prelude::*;
use lofty::probe::Probe;
use lofty::tag::{ItemKey, ItemValue, Tag, TagItem, TagType};
use serde::{Deserialize, Serialize};
use std::cmp::Reverse;
use std::collections::HashMap;
use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicUsize, Ordering};
use std::sync::{Mutex, OnceLock};
use symphonia::core::audio::{Channels, SampleBuffer};
use symphonia::core::codecs::{CODEC_TYPE_NULL, DecoderOptions};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;
use tauri::{AppHandle, Emitter};

/// ReplayGain 2.0 reference loudness in LUFS.
const REPLAYGAIN_TARGET_LUFS: f64 = -18.0;
/// Opus R128 tags are relative to -23 LUFS.
const R128_TARGET_LUFS: f64 = -23.0;

static BUSY: AtomicBool = AtomicBool::new(false);
static CANCEL: AtomicBool = AtomicBool::new(false);
static PENDING: OnceLock<Mutex<Option<PendingAnalysis>>> = OnceLock::new();

#[derive(Deserialize)]
pub struct LoudnessTrackInput {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    #[serde(default)]
    pub album_artist: Option<String>,
}

#[derive(Serialize, Clone)]
pub struct LoudnessTrackResult {
    pub path: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub ok: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_gain_db: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub track_peak: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_gain_db: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_peak: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub loudness_lufs: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub album_lufs: Option<f64>,
}

#[derive(Serialize)]
pub struct LoudnessAnalysisResult {
    pub total: u32,
    pub analyzed: u32,
    pub failed: u32,
    pub albums: u32,
    pub tracks: Vec<LoudnessTrackResult>,
}

#[derive(Serialize, Clone)]
pub struct LoudnessApplyFailure {
    pub path: String,
    pub title: String,
    pub error: String,
}

#[derive(Serialize)]
pub struct LoudnessApplyResult {
    pub total: u32,
    pub written: u32,
    pub failed: u32,
    pub failures: Vec<LoudnessApplyFailure>,
}

#[derive(Serialize, Clone)]
pub struct LoudnessProgress {
    pub phase: String,
    pub done: u32,
    pub total: u32,
    pub title: String,
}

#[derive(Clone)]
struct PendingTrack {
    path: String,
    title: String,
    track_gain_db: f64,
    track_peak: f64,
    album_gain_db: Option<f64>,
    album_peak: Option<f64>,
}

struct PendingAnalysis {
    tracks: Vec<PendingTrack>,
}

fn pending_lock() -> &'static Mutex<Option<PendingAnalysis>> {
    PENDING.get_or_init(|| Mutex::new(None))
}

struct BusyGuard;

impl BusyGuard {
    fn acquire() -> Result<Self, String> {
        if BUSY.swap(true, Ordering::SeqCst) {
            return Err("Loudness processing is already running".to_string());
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
        "loudness:progress",
        LoudnessProgress {
            phase: phase.to_string(),
            done,
            total,
            title: title.to_string(),
        },
    );
}

pub fn analyze(
    app: &AppHandle,
    inputs: Vec<LoudnessTrackInput>,
) -> Result<LoudnessAnalysisResult, String> {
    let _guard = BusyGuard::acquire()?;
    CANCEL.store(false, Ordering::SeqCst);
    *pending_lock().lock().unwrap_or_else(|e| e.into_inner()) = None;

    let total = inputs.len() as u32;
    if total == 0 {
        return Ok(LoudnessAnalysisResult {
            total: 0,
            analyzed: 0,
            failed: 0,
            albums: 0,
            tracks: Vec::new(),
        });
    }

    // Group tracks by album so album gain can be measured across the whole album.
    let mut group_index: HashMap<String, usize> = HashMap::new();
    let mut groups: Vec<Vec<usize>> = Vec::new();
    for (i, track) in inputs.iter().enumerate() {
        let album_artist = track
            .album_artist
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or(track.artist.trim());
        let key = format!(
            "{}\u{1f}{}",
            album_artist.to_lowercase(),
            track.album.trim().to_lowercase()
        );
        let group = match group_index.get(&key) {
            Some(&idx) => idx,
            None => {
                let idx = groups.len();
                group_index.insert(key, idx);
                groups.push(Vec::new());
                idx
            }
        };
        groups[group].push(i);
    }

    // Largest albums first so a single long album does not become a tail straggler.
    groups.sort_by_key(|g| Reverse(g.len()));

    let workers = worker_count(groups.len().min(8));
    let next_group = AtomicUsize::new(0);
    let done = AtomicU32::new(0);
    let outcomes: Mutex<Vec<GroupOutcome>> = Mutex::new(Vec::new());
    let inputs_ref = &inputs;
    let groups_ref = &groups;
    let app_ref = &app;
    emit_progress(app, "analyze", 0, total, "");

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    if CANCEL.load(Ordering::Relaxed) {
                        break;
                    }
                    let group_index = next_group.fetch_add(1, Ordering::Relaxed);
                    let Some(group) = groups_ref.get(group_index) else {
                        break;
                    };
                    let outcome = analyze_group(app_ref, inputs_ref, group, total, &done);
                    outcomes
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .push(outcome);
                }
            });
        }
    });

    if CANCEL.load(Ordering::SeqCst) {
        return Err("cancelled".to_string());
    }

    let mut results: Vec<Option<LoudnessTrackResult>> = (0..inputs.len()).map(|_| None).collect();
    let mut analyzed = 0u32;
    let mut failed = 0u32;
    let mut albums = 0u32;
    for outcome in outcomes.into_inner().unwrap_or_else(|e| e.into_inner()) {
        analyzed += outcome.analyzed;
        failed += outcome.failed;
        albums += outcome.album_count;
        for (idx, result) in outcome.results {
            results[idx] = Some(result);
        }
    }

    let tracks: Vec<LoudnessTrackResult> = results.into_iter().flatten().collect::<Vec<_>>();
    let mut pending_tracks: Vec<PendingTrack> = Vec::new();

    for result in &tracks {
        if !result.ok {
            continue;
        }
        let Some(track_gain_db) = result.track_gain_db else {
            continue;
        };
        let Some(track_peak) = result.track_peak else {
            continue;
        };
        pending_tracks.push(PendingTrack {
            path: result.path.clone(),
            title: result.title.clone(),
            track_gain_db,
            track_peak,
            album_gain_db: result.album_gain_db,
            album_peak: result.album_peak,
        });
    }

    *pending_lock().lock().unwrap_or_else(|e| e.into_inner()) = Some(PendingAnalysis {
        tracks: pending_tracks,
    });
    emit_progress(app, "analyze", total, total, "");

    Ok(LoudnessAnalysisResult {
        total,
        analyzed,
        failed,
        albums,
        tracks,
    })
}

fn worker_count(max_workers: usize) -> usize {
    std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .min(max_workers.max(1))
        .max(1)
}

struct GroupOutcome {
    results: Vec<(usize, LoudnessTrackResult)>,
    analyzed: u32,
    failed: u32,
    album_count: u32,
}

fn analyze_group(
    app: &AppHandle,
    inputs: &[LoudnessTrackInput],
    group: &[usize],
    total: u32,
    done: &AtomicU32,
) -> GroupOutcome {
    let mut results: Vec<(usize, LoudnessTrackResult)> = Vec::with_capacity(group.len());
    let mut album_blocks: Vec<f64> = Vec::new();
    let mut album_peak = 0.0f64;
    let mut album_complete = true;
    let mut successful_positions: Vec<usize> = Vec::new();
    let mut analyzed = 0u32;
    let mut failed = 0u32;

    for &idx in group {
        if CANCEL.load(Ordering::Relaxed) {
            break;
        }
        let track = &inputs[idx];
        let result_and_position = match analyze_file(Path::new(&track.path), &CANCEL) {
            Ok(measurement) => {
                let gain_db = REPLAYGAIN_TARGET_LUFS - measurement.loudness_lufs;
                album_peak = album_peak.max(measurement.peak);
                album_blocks.extend_from_slice(&measurement.blocks);
                analyzed += 1;
                Some((
                    LoudnessTrackResult {
                        path: track.path.clone(),
                        title: track.title.clone(),
                        artist: track.artist.clone(),
                        album: track.album.clone(),
                        ok: true,
                        error: None,
                        track_gain_db: Some(gain_db),
                        track_peak: Some(measurement.peak),
                        album_gain_db: None,
                        album_peak: None,
                        loudness_lufs: Some(measurement.loudness_lufs),
                        album_lufs: None,
                    },
                    true,
                ))
            }
            Err(AnalyzeError::Cancelled) => break,
            Err(AnalyzeError::Failed(message)) => {
                album_complete = false;
                failed += 1;
                Some((
                    LoudnessTrackResult {
                        path: track.path.clone(),
                        title: track.title.clone(),
                        artist: track.artist.clone(),
                        album: track.album.clone(),
                        ok: false,
                        error: Some(message),
                        track_gain_db: None,
                        track_peak: None,
                        album_gain_db: None,
                        album_peak: None,
                        loudness_lufs: None,
                        album_lufs: None,
                    },
                    false,
                ))
            }
        };
        if let Some((result, succeeded)) = result_and_position {
            if succeeded {
                successful_positions.push(results.len());
            }
            results.push((idx, result));
        }
        let progress = done.fetch_add(1, Ordering::Relaxed) + 1;
        emit_progress(app, "analyze", progress, total, &track.title);
    }

    let mut album_count = 0u32;
    if album_complete && !successful_positions.is_empty() {
        if let Some(album_lufs) = integrated_loudness(&album_blocks) {
            let album_gain = REPLAYGAIN_TARGET_LUFS - album_lufs;
            album_count = 1;
            for &position in &successful_positions {
                if let Some((_, result)) = results.get_mut(position) {
                    result.album_gain_db = Some(album_gain);
                    result.album_peak = Some(album_peak);
                    result.album_lufs = Some(album_lufs);
                }
            }
        }
    }

    GroupOutcome {
        results,
        analyzed,
        failed,
        album_count,
    }
}

pub fn apply(app: &AppHandle) -> Result<LoudnessApplyResult, String> {
    let _guard = BusyGuard::acquire()?;
    let pending = pending_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take()
        .ok_or_else(|| "No loudness analysis results to apply".to_string())?;

    let total = pending.tracks.len() as u32;
    let written = AtomicU32::new(0);
    let failed = AtomicU32::new(0);
    let failures: Mutex<Vec<LoudnessApplyFailure>> = Mutex::new(Vec::new());
    let workers = worker_count(total as usize);
    let next_track = AtomicUsize::new(0);
    let done = AtomicU32::new(0);
    let tracks_ref = &pending.tracks;
    let app_ref = &app;
    emit_progress(app, "apply", 0, total, "");

    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(|| {
                loop {
                    let i = next_track.fetch_add(1, Ordering::Relaxed);
                    let Some(track) = tracks_ref.get(i) else {
                        break;
                    };
                    match write_loudness_tags(track) {
                        Ok(()) => {
                            written.fetch_add(1, Ordering::Relaxed);
                        }
                        Err(error) => {
                            failed.fetch_add(1, Ordering::Relaxed);
                            failures.lock().unwrap_or_else(|e| e.into_inner()).push(
                                LoudnessApplyFailure {
                                    path: track.path.clone(),
                                    title: track.title.clone(),
                                    error,
                                },
                            );
                        }
                    }
                    let progress = done.fetch_add(1, Ordering::Relaxed) + 1;
                    emit_progress(app_ref, "apply", progress, total, &track.title);
                }
            });
        }
    });

    let mut failures = failures.into_inner().unwrap_or_else(|e| e.into_inner());
    failures.sort_by(|a, b| a.path.cmp(&b.path));
    emit_progress(app, "apply", total, total, "");

    Ok(LoudnessApplyResult {
        total,
        written: written.load(Ordering::Relaxed),
        failed: failed.load(Ordering::Relaxed),
        failures,
    })
}

struct TrackMeasurement {
    loudness_lufs: f64,
    peak: f64,
    blocks: Vec<f64>,
}

enum AnalyzeError {
    Cancelled,
    Failed(String),
}

impl AnalyzeError {
    fn failed(message: impl Into<String>) -> Self {
        Self::Failed(message.into())
    }
}

fn analyze_file(path: &Path, cancel: &AtomicBool) -> Result<TrackMeasurement, AnalyzeError> {
    let file =
        File::open(path).map_err(|e| AnalyzeError::failed(format!("could not open file: {e}")))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| AnalyzeError::failed(format!("unsupported or unreadable audio: {e}")))?;
    let mut reader = probed.format;
    let track = reader
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| AnalyzeError::failed("no supported audio stream"))?;
    let track_id = track.id;
    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| AnalyzeError::failed(format!("unsupported audio codec: {e}")))?;

    let mut meter: Option<Meter> = None;
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        if cancel.load(Ordering::SeqCst) {
            return Err(AnalyzeError::Cancelled);
        }
        let packet = match reader.next_packet() {
            Ok(packet) => packet,
            Err(SymphoniaError::IoError(e)) if e.kind() == std::io::ErrorKind::UnexpectedEof => {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };
        if packet.track_id() != track_id {
            continue;
        }
        match decoder.decode(&packet) {
            Ok(decoded) => {
                let spec = *decoded.spec();
                let channels = spec.channels.count().max(1);
                if meter.is_none() {
                    meter = Some(Meter::new(spec.rate, spec.channels));
                }
                let needed = decoded.capacity() as usize * channels;
                let needs_alloc = sample_buf
                    .as_ref()
                    .map(|buf| buf.capacity() < needed)
                    .unwrap_or(true);
                if needs_alloc {
                    sample_buf = Some(SampleBuffer::<f32>::new(decoded.capacity() as u64, spec));
                }
                if let Some(buf) = sample_buf.as_mut() {
                    buf.copy_interleaved_ref(decoded);
                    if let Some(m) = meter.as_mut() {
                        m.process(buf.samples(), channels);
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(SymphoniaError::ResetRequired) => decoder.reset(),
            Err(_) => break,
        }
    }

    let meter = meter.ok_or_else(|| AnalyzeError::failed("no audio frames could be decoded"))?;
    if meter.blocks.is_empty() {
        return Err(AnalyzeError::failed(
            "track is too short or silent to measure",
        ));
    }
    let loudness_lufs = integrated_loudness(&meter.blocks)
        .ok_or_else(|| AnalyzeError::failed("track is silent or too quiet to measure"))?;
    Ok(TrackMeasurement {
        loudness_lufs,
        peak: meter.peak as f64,
        blocks: meter.blocks,
    })
}

#[derive(Clone)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
    z1: f32,
    z2: f32,
}

impl Biquad {
    fn new(b0: f64, b1: f64, b2: f64, a1: f64, a2: f64) -> Self {
        Self {
            b0: b0 as f32,
            b1: b1 as f32,
            b2: b2 as f32,
            a1: a1 as f32,
            a2: a2 as f32,
            z1: 0.0,
            z2: 0.0,
        }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        let y = self.b0 * x + self.z1;
        self.z1 = self.b1 * x - self.a1 * y + self.z2;
        self.z2 = self.b2 * x - self.a2 * y;
        y
    }
}

struct ChannelFilter {
    shelf: Biquad,
    highpass: Biquad,
}

impl ChannelFilter {
    fn new(sample_rate: f64) -> Self {
        // K-weighting coefficients derived from the ITU-R BS.1770 prototype filters.
        let shelf = {
            let f0 = 1681.974450955533f64;
            let g = 3.999843853973347f64;
            let q = 0.7071752369554196f64;
            let k = (std::f64::consts::PI * f0 / sample_rate).tan();
            let vh = 10f64.powf(g / 20.0);
            let vb = vh.powf(0.4996667741545416);
            let a0 = 1.0 + k / q + k * k;
            Biquad::new(
                (vh + vb * k / q + k * k) / a0,
                2.0 * (k * k - vh) / a0,
                (vh - vb * k / q + k * k) / a0,
                2.0 * (k * k - 1.0) / a0,
                (1.0 - k / q + k * k) / a0,
            )
        };
        let highpass = {
            let f0 = 38.13547087602444f64;
            let q = 0.5003270373238773f64;
            let k = (std::f64::consts::PI * f0 / sample_rate).tan();
            let a0 = 1.0 + k / q + k * k;
            Biquad::new(
                1.0,
                -2.0,
                1.0,
                2.0 * (k * k - 1.0) / a0,
                (1.0 - k / q + k * k) / a0,
            )
        };
        Self { shelf, highpass }
    }

    #[inline]
    fn process(&mut self, x: f32) -> f32 {
        self.highpass.process(self.shelf.process(x))
    }
}

struct Meter {
    filters: Vec<ChannelFilter>,
    weights: Vec<f32>,
    hop_len: usize,
    hop_fill: usize,
    hop_sum: f64,
    hop_means: [f64; 4],
    hop_index: usize,
    blocks: Vec<f64>,
    peak: f32,
}

fn channel_weight(channel: Channels) -> f32 {
    if channel == Channels::LFE1 || channel == Channels::LFE2 {
        return 0.0;
    }
    match channel {
        Channels::FRONT_LEFT
        | Channels::FRONT_RIGHT
        | Channels::FRONT_CENTRE
        | Channels::FRONT_LEFT_CENTRE
        | Channels::FRONT_RIGHT_CENTRE => 1.0,
        _ => 1.41,
    }
}

impl Meter {
    fn new(sample_rate: u32, channels: Channels) -> Self {
        let rate = if sample_rate == 0 { 44100 } else { sample_rate };
        let count = channels.count().max(1);
        let mut filters: Vec<ChannelFilter> = channels
            .iter()
            .map(|_| ChannelFilter::new(rate as f64))
            .collect();
        let mut weights: Vec<f32> = channels.iter().map(channel_weight).collect();
        if filters.len() != count {
            filters = (0..count)
                .map(|_| ChannelFilter::new(rate as f64))
                .collect();
            weights = vec![1.0; count];
        }
        if weights.len() != count {
            weights = vec![1.0; count];
        }
        Self {
            filters,
            weights,
            hop_len: (rate as usize / 10).max(1),
            hop_fill: 0,
            hop_sum: 0.0,
            hop_means: [0.0; 4],
            hop_index: 0,
            blocks: Vec::new(),
            peak: 0.0,
        }
    }

    fn process(&mut self, samples: &[f32], channels: usize) {
        if channels == 0 || self.filters.len() < channels {
            return;
        }
        for frame in samples.chunks_exact(channels) {
            let mut frame_energy = 0.0f32;
            for (ch, &raw) in frame.iter().enumerate() {
                let abs = raw.abs();
                if abs > self.peak {
                    self.peak = abs;
                }
                let y = self.filters[ch].process(raw);
                frame_energy += self.weights[ch] * y * y;
            }
            self.hop_sum += frame_energy as f64;
            self.hop_fill += 1;
            if self.hop_fill >= self.hop_len {
                let mean = self.hop_sum / self.hop_len as f64;
                self.hop_sum = 0.0;
                self.hop_fill = 0;
                self.hop_means[self.hop_index % 4] = mean;
                self.hop_index += 1;
                if self.hop_index >= 4 {
                    let block = self.hop_means.iter().sum::<f64>() / 4.0;
                    self.blocks.push(block);
                }
            }
        }
    }
}

fn integrated_loudness(blocks: &[f64]) -> Option<f64> {
    if blocks.is_empty() {
        return None;
    }
    // Energy corresponding to the -70 LUFS absolute gate.
    let abs_threshold = 10f64.powf((-70.0 + 0.691) / 10.0);
    let above_abs: Vec<f64> = blocks
        .iter()
        .copied()
        .filter(|&e| e.is_finite() && e > abs_threshold)
        .collect();
    if above_abs.is_empty() {
        return None;
    }
    let mean_abs = above_abs.iter().sum::<f64>() / above_abs.len() as f64;
    if !(mean_abs > 0.0) {
        return None;
    }
    // Relative gate is 10 LU below the absolute-gated mean energy.
    let rel_threshold = mean_abs / 10.0;
    let mut sum = 0.0;
    let mut count = 0usize;
    for &energy in &above_abs {
        if energy > rel_threshold {
            sum += energy;
            count += 1;
        }
    }
    if count == 0 {
        return None;
    }
    let gated_mean = sum / count as f64;
    if !(gated_mean > 0.0) {
        return None;
    }
    Some(-0.691 + 10.0 * gated_mean.log10())
}

fn is_replaygain_key(key: &ItemKey) -> bool {
    match key {
        ItemKey::ReplayGainAlbumGain
        | ItemKey::ReplayGainAlbumPeak
        | ItemKey::ReplayGainTrackGain
        | ItemKey::ReplayGainTrackPeak => true,
        ItemKey::Unknown(name) => {
            let upper = name.to_ascii_uppercase();
            upper.contains("REPLAYGAIN") || upper.starts_with("R128_")
        }
        _ => false,
    }
}

fn format_gain_db(gain: f64) -> String {
    if gain >= 0.0 {
        format!("+{gain:.2} dB")
    } else {
        format!("{gain:.2} dB")
    }
}

fn format_peak(peak: f64) -> String {
    format!("{peak:.6}")
}

fn format_r128_gain(gain_db_rg: f64) -> String {
    let gain_db = gain_db_rg + (R128_TARGET_LUFS - REPLAYGAIN_TARGET_LUFS);
    let q = (gain_db * 256.0).round() as i64;
    q.to_string()
}

fn write_loudness_tags(track: &PendingTrack) -> Result<(), String> {
    let file_path = Path::new(&track.path);
    let mut tagged = Probe::open(file_path)
        .and_then(|p| p.read())
        .map_err(|e| e.to_string())?;
    let is_opus = tagged.file_type() == FileType::Opus;

    let tag_types: Vec<TagType> = tagged.tags().iter().map(|t| t.tag_type()).collect();
    for tag_type in tag_types {
        if let Some(tag) = tagged.tag_mut(tag_type) {
            tag.retain(|item| !is_replaygain_key(item.key()));
        }
    }

    let primary_type = tagged.primary_tag_type();
    if !tagged.contains_tag_type(primary_type) {
        tagged.insert_tag(Tag::new(primary_type));
    }
    let tag = tagged
        .primary_tag_mut()
        .ok_or_else(|| "file format does not support tags".to_string())?;

    if is_opus {
        tag.insert_unchecked(TagItem::new(
            ItemKey::Unknown("R128_TRACK_GAIN".to_string()),
            ItemValue::Text(format_r128_gain(track.track_gain_db)),
        ));
        if let Some(album_gain) = track.album_gain_db {
            tag.insert_unchecked(TagItem::new(
                ItemKey::Unknown("R128_ALBUM_GAIN".to_string()),
                ItemValue::Text(format_r128_gain(album_gain)),
            ));
        }
    } else {
        tag.insert_text(
            ItemKey::ReplayGainTrackGain,
            format_gain_db(track.track_gain_db),
        );
        if let Some(album_gain) = track.album_gain_db {
            tag.insert_text(ItemKey::ReplayGainAlbumGain, format_gain_db(album_gain));
        }
    }

    tag.insert_text(ItemKey::ReplayGainTrackPeak, format_peak(track.track_peak));
    if let Some(album_peak) = track.album_peak {
        tag.insert_text(ItemKey::ReplayGainAlbumPeak, format_peak(album_peak));
    }

    tagged
        .save_to_path(file_path, WriteOptions::default())
        .map_err(|e| e.to_string())?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sine_wave_loudness_matches_bs1770_reference() {
        // A 0 dBFS 1 kHz sine in both stereo channels reads approximately 0.0 LUFS.
        let rate = 48000u32;
        let channels = Channels::FRONT_LEFT | Channels::FRONT_RIGHT;
        let mut meter = Meter::new(rate, channels);
        let frames = rate as usize * 2;
        let mut samples = Vec::with_capacity(frames * 2);
        for i in 0..frames {
            let value = (2.0 * std::f64::consts::PI * 1000.0 * i as f64 / rate as f64).sin() as f32;
            samples.push(value);
            samples.push(value);
        }
        meter.process(&samples, 2);
        let loudness = integrated_loudness(&meter.blocks).expect("loudness");
        assert!(loudness.abs() < 0.1, "unexpected loudness: {loudness}");
    }

    #[test]
    fn r128_conversion_has_five_db_offset() {
        // ReplayGain -5 dB corresponds to R128 -10 dB, i.e. -2560 in Q7.8.
        assert_eq!(format_r128_gain(-5.0), "-2560");
    }

    #[test]
    fn detects_replaygain_and_r128_keys() {
        assert!(is_replaygain_key(&ItemKey::ReplayGainTrackGain));
        assert!(is_replaygain_key(&ItemKey::Unknown(
            "replaygain_track_range".to_string()
        )));
        assert!(is_replaygain_key(&ItemKey::Unknown(
            "R128_TRACK_GAIN".to_string()
        )));
        assert!(!is_replaygain_key(&ItemKey::TrackTitle));
    }
}

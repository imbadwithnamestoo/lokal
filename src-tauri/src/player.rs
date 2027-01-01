use crate::symphonia_source::SymphoniaSource;
use rodio::{OutputStream, OutputStreamHandle, Sink};
use souvlaki::{
    MediaControlEvent, MediaControls, MediaMetadata, MediaPlayback, MediaPosition, PlatformConfig,
    SeekDirection,
};
use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Sender};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter, Manager};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NormalizationMode {
    Off,
    Track,
    Album,
}

impl NormalizationMode {
    pub fn from_config(value: &str) -> Self {
        match value {
            "track" => Self::Track,
            "album" => Self::Album,
            _ => Self::Off,
        }
    }
}

#[derive(Default, Clone)]
struct RgTags {
    track_gain: Option<f32>,
    track_peak: Option<f32>,
    album_gain: Option<f32>,
    album_peak: Option<f32>,
}

enum MprisCmd {
    Playback(MediaPlayback),
    Volume(f64),
    Metadata {
        title: String,
        artist: String,
        album: String,
        duration: Duration,
        cover_url: Option<String>,
    },
    Event(MediaControlEvent),
}

struct CrossfadeState {
    generation: u64,
    sink: Sink,
    gain: f32,
}

struct Inner {
    handle: Mutex<OutputStreamHandle>,
    sink: Mutex<Option<Sink>>,
    paused: Mutex<bool>,
    current_path: Mutex<Option<String>>,
    current_duration: Mutex<f64>,
    post_promote_tail: Mutex<Option<f64>>,
    base_secs: Mutex<f64>,
    volume: Mutex<f32>,
    seeking: Mutex<bool>,
    seek_lock: Mutex<()>,
    mpris_tx: Mutex<Option<Sender<MprisCmd>>>,
    app: Mutex<Option<AppHandle>>,
    preloaded: Mutex<bool>,
    next_path: Mutex<Option<String>>,
    next_duration: Mutex<f64>,
    normalization: Mutex<NormalizationMode>,
    rg_cache: Mutex<HashMap<String, RgTags>>,
    crossfade: Mutex<Option<CrossfadeState>>,
    fade_generation: AtomicU64,
    sleep_gain: Mutex<f32>,
    sink_gain: Mutex<f32>,
    sleep_generation: AtomicU64,
}

static PLAYER: OnceLock<Inner> = OnceLock::new();

fn init() -> Result<&'static Inner, String> {
    if let Some(inner) = PLAYER.get() {
        return Ok(inner);
    }
    let (stream, handle) = OutputStream::try_default().map_err(|e| e.to_string())?;
    Box::leak(Box::new(stream));
    let inner = Inner {
        handle: Mutex::new(handle),
        sink: Mutex::new(None),
        paused: Mutex::new(false),
        current_path: Mutex::new(None),
        current_duration: Mutex::new(0.0),
        post_promote_tail: Mutex::new(None),
        base_secs: Mutex::new(0.0),
        volume: Mutex::new(0.75),
        seeking: Mutex::new(false),
        seek_lock: Mutex::new(()),
        mpris_tx: Mutex::new(None),
        app: Mutex::new(None),
        preloaded: Mutex::new(false),
        next_path: Mutex::new(None),
        next_duration: Mutex::new(0.0),
        normalization: Mutex::new(NormalizationMode::Off),
        rg_cache: Mutex::new(HashMap::new()),
        crossfade: Mutex::new(None),
        fade_generation: AtomicU64::new(0),
        sleep_gain: Mutex::new(1.0),
        sink_gain: Mutex::new(1.0),
        sleep_generation: AtomicU64::new(0),
    };
    let _ = PLAYER.set(inner);
    let inner = PLAYER.get().unwrap();
    init_mpris(inner);
    Ok(inner)
}

/// Apply the user's master volume together with any active fade multipliers
/// (crossfade between tracks and sleep-timer fade-out).
fn apply_volumes(inner: &Inner) {
    let master = *inner.volume.lock().unwrap_or_else(|e| e.into_inner());
    let sleep = *inner.sleep_gain.lock().unwrap_or_else(|e| e.into_inner());
    let incoming = *inner.sink_gain.lock().unwrap_or_else(|e| e.into_inner());
    if let Ok(guard) = inner.sink.lock() {
        if let Some(sink) = guard.as_ref() {
            sink.set_volume(master * sleep * incoming);
        }
    }
    let crossfade = inner.crossfade.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(state) = crossfade.as_ref() {
        state.sink.set_volume(master * sleep * state.gain);
    }
}

fn init_mpris(inner: &'static Inner) {
    let config = PlatformConfig {
        dbus_name: "lokalmusic",
        display_name: "Lokal Music",
        hwnd: None,
    };
    let mut controls = match MediaControls::new(config) {
        Ok(c) => c,
        Err(_) => return,
    };

    // The D-Bus callback runs on souvlaki's own thread while it holds interface
    // locks. Never touch playback state from there: forward every command to a
    // dedicated worker thread that owns the MediaControls handle.
    let (tx, rx) = mpsc::channel::<MprisCmd>();
    let callback_tx = tx.clone();
    if controls
        .attach(move |event| {
            let _ = callback_tx.send(MprisCmd::Event(event));
        })
        .is_err()
    {
        return;
    }
    *inner.mpris_tx.lock().unwrap_or_else(|e| e.into_inner()) = Some(tx);

    let _ = std::thread::Builder::new()
        .name("lokalmusic-mpris".into())
        .spawn(move || {
            for cmd in rx {
                match cmd {
                    MprisCmd::Playback(state) => {
                        let _ = controls.set_playback(state);
                    }
                    MprisCmd::Volume(volume) => {
                        let _ = controls.set_volume(volume);
                    }
                    MprisCmd::Metadata {
                        title,
                        artist,
                        album,
                        duration,
                        cover_url,
                    } => {
                        let _ = controls.set_metadata(MediaMetadata {
                            title: Some(&title),
                            artist: Some(&artist),
                            album: Some(&album),
                            duration: Some(duration),
                            cover_url: cover_url.as_deref(),
                        });
                    }
                    MprisCmd::Event(event) => handle_mpris_event(inner, event),
                }
            }
        });
}

fn mpris_send(inner: &Inner, cmd: MprisCmd) {
    let tx = inner
        .mpris_tx
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if let Some(tx) = tx {
        let _ = tx.send(cmd);
    }
}

fn app_handle(inner: &Inner) -> Option<AppHandle> {
    inner.app.lock().unwrap_or_else(|e| e.into_inner()).clone()
}

fn clamp_position(inner: &Inner, secs: f64) -> f64 {
    let duration = *inner
        .current_duration
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let clamped = secs.max(0.0);
    if duration > 0.0 {
        clamped.min(duration)
    } else {
        clamped
    }
}

fn handle_mpris_event(inner: &'static Inner, event: MediaControlEvent) {
    match event {
        MediaControlEvent::Play => {
            let _ = unpause_inner(inner);
        }
        MediaControlEvent::Pause => {
            let _ = pause_inner(inner);
        }
        MediaControlEvent::Toggle => {
            let _ = toggle_pause_inner(inner);
        }
        MediaControlEvent::Stop => {
            let _ = stop_inner(inner);
        }
        MediaControlEvent::SetVolume(v) => {
            let clamped = v.clamp(0.0, 1.0) as f32;
            let _ = set_volume_inner(inner, clamped);
            if let Some(app) = app_handle(inner) {
                let _ = app.emit("mpris:volume", clamped);
            }
        }
        MediaControlEvent::SetPosition(pos) => {
            let target = clamp_position(inner, pos.0.as_secs_f64());
            let _ = seek_inner(inner, target);
        }
        MediaControlEvent::SeekBy(direction, offset) => {
            let cur = position();
            let delta = offset.as_secs_f64();
            let target = match direction {
                SeekDirection::Forward => cur + delta,
                SeekDirection::Backward => (cur - delta).max(0.0),
            };
            let target = clamp_position(inner, target);
            let _ = seek_inner(inner, target);
        }
        MediaControlEvent::Seek(direction) => {
            let target = match direction {
                SeekDirection::Forward => position() + 10.0,
                SeekDirection::Backward => (position() - 10.0).max(0.0),
            };
            let target = clamp_position(inner, target);
            let _ = seek_inner(inner, target);
        }
        MediaControlEvent::Next => {
            if let Some(app) = app_handle(inner) {
                let _ = app.emit("mpris:next", ());
            }
        }
        MediaControlEvent::Previous => {
            // Match common player behaviour: restart the current track when
            // past the intro, otherwise go to the previous queue item.
            if position() > 3.0 {
                let _ = seek_inner(inner, 0.0);
            } else if let Some(app) = app_handle(inner) {
                let _ = app.emit("mpris:prev", ());
            }
        }
        MediaControlEvent::Raise => {
            if let Some(app) = app_handle(inner) {
                if let Some(window) = app.get_webview_window("main") {
                    let _ = window.unminimize();
                    let _ = window.show();
                    let _ = window.set_focus();
                }
            }
        }
        MediaControlEvent::Quit => {
            if let Some(app) = app_handle(inner) {
                app.exit(0);
            }
        }
        MediaControlEvent::OpenUri(_) => {}
    }
}

pub fn set_app_handle(app: AppHandle) {
    if let Ok(inner) = init() {
        *inner.app.lock().unwrap_or_else(|e| e.into_inner()) = Some(app);
    }
}

fn set_playback(inner: &Inner, state: MediaPlayback) {
    let playing = matches!(state, MediaPlayback::Playing { .. });
    mpris_send(inner, MprisCmd::Playback(state));
    if let Some(app) = app_handle(inner) {
        let _ = app.emit("mpris:playback", playing);
    }
}

fn parse_gain_db(raw: &str) -> Option<f32> {
    let cleaned = raw
        .trim()
        .trim_end_matches("dB")
        .trim_end_matches("db")
        .trim();
    cleaned.parse::<f32>().ok().filter(|v| v.is_finite())
}

fn parse_peak(raw: &str) -> Option<f32> {
    raw.trim()
        .parse::<f32>()
        .ok()
        .filter(|v| v.is_finite() && *v > 0.0)
}

fn read_rg_tags(path: &str) -> RgTags {
    use lofty::file::TaggedFileExt;
    use lofty::tag::{ItemKey, ItemValue};
    let mut rg = RgTags::default();
    let Ok(tagged) = lofty::read_from_path(path) else {
        return rg;
    };
    for tag in tagged.tags() {
        for item in tag.items() {
            let text = match item.value() {
                ItemValue::Text(s) | ItemValue::Locator(s) => s.clone(),
                _ => continue,
            };
            match item.key() {
                ItemKey::ReplayGainTrackGain => {
                    if rg.track_gain.is_none() {
                        rg.track_gain = parse_gain_db(&text);
                    }
                }
                ItemKey::ReplayGainTrackPeak => {
                    if rg.track_peak.is_none() {
                        rg.track_peak = parse_peak(&text);
                    }
                }
                ItemKey::ReplayGainAlbumGain => {
                    if rg.album_gain.is_none() {
                        rg.album_gain = parse_gain_db(&text);
                    }
                }
                ItemKey::ReplayGainAlbumPeak => {
                    if rg.album_peak.is_none() {
                        rg.album_peak = parse_peak(&text);
                    }
                }
                ItemKey::Unknown(name) => {
                    // Opus R128 tags are Q7.8 fixed-point dB relative to -23 LUFS.
                    // ReplayGain references -18 LUFS, hence the +5 dB offset.
                    let upper = name.to_ascii_uppercase();
                    if upper == "R128_TRACK_GAIN" && rg.track_gain.is_none() {
                        if let Ok(q) = text.trim().parse::<i64>() {
                            rg.track_gain = Some(q as f32 / 256.0 + 5.0);
                        }
                    } else if upper == "R128_ALBUM_GAIN" && rg.album_gain.is_none() {
                        if let Ok(q) = text.trim().parse::<i64>() {
                            rg.album_gain = Some(q as f32 / 256.0 + 5.0);
                        }
                    }
                }
                _ => {}
            }
        }
        if rg.track_gain.is_some() || rg.album_gain.is_some() {
            break;
        }
    }
    rg
}

fn linear_gain(rg: &RgTags, mode: NormalizationMode) -> f32 {
    let (gain_db, peak) = match mode {
        NormalizationMode::Off => return 1.0,
        NormalizationMode::Track => match (rg.track_gain, rg.track_peak) {
            (Some(g), p) => (g, p.or(rg.album_peak)),
            (None, _) => match (rg.album_gain, rg.album_peak) {
                (Some(g), p) => (g, p.or(rg.track_peak)),
                _ => return 1.0,
            },
        },
        NormalizationMode::Album => match (rg.album_gain, rg.album_peak) {
            (Some(g), p) => (g, p.or(rg.track_peak)),
            (None, _) => match (rg.track_gain, rg.track_peak) {
                (Some(g), p) => (g, p.or(rg.album_peak)),
                _ => return 1.0,
            },
        },
    };

    let db = gain_db.clamp(-60.0, 30.0);
    let mut linear = 10f32.powf(db / 20.0);
    if let Some(peak) = peak {
        if peak > 0.0 && linear * peak > 1.0 {
            linear = 1.0 / peak;
        }
    }
    if linear.is_finite() && linear > 0.0 {
        linear
    } else {
        1.0
    }
}

fn gain_for_path(inner: &Inner, path: &str) -> f32 {
    let mode = *inner
        .normalization
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if mode == NormalizationMode::Off {
        return 1.0;
    }
    let tags = {
        let mut cache = inner.rg_cache.lock().unwrap_or_else(|e| e.into_inner());
        cache
            .entry(path.to_string())
            .or_insert_with(|| read_rg_tags(path))
            .clone()
    };
    linear_gain(&tags, mode)
}

pub fn clear_replaygain_cache() {
    if let Ok(inner) = init() {
        inner
            .rg_cache
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clear();
    }
}

pub fn set_normalization_mode(mode: NormalizationMode) {
    let Ok(inner) = init() else {
        return;
    };
    let previous = {
        let mut guard = inner
            .normalization
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        std::mem::replace(&mut *guard, mode)
    };
    if previous == mode {
        return;
    }
    let Ok(_guard) = inner.seek_lock.lock() else {
        return;
    };
    let path = inner
        .current_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let Some(path) = path else {
        return;
    };
    let pos = position();
    let was_paused = *inner.paused.lock().unwrap_or_else(|e| e.into_inner());
    clear_preload(inner);
    let _ = rebuild_at(inner, &path, pos, was_paused);
}

fn build_sink(inner: &Inner, path: &str, start_paused: bool) -> Result<Sink, String> {
    crate::visualizer::clear();
    let source = SymphoniaSource::new(Path::new(path), gain_for_path(inner, path))?;
    let handle = inner.handle.lock().map_err(|_| "lock error")?;
    let sink = Sink::try_new(&handle).map_err(|e| e.to_string())?;
    let vol = *inner.volume.lock().unwrap_or_else(|e| e.into_inner());
    let sleep = *inner.sleep_gain.lock().unwrap_or_else(|e| e.into_inner());
    sink.set_volume(vol * sleep);
    sink.append(source);
    if start_paused {
        sink.pause();
    }
    Ok(sink)
}

pub fn set_output_device(name: Option<&str>) -> Result<(), String> {
    use rodio::cpal::traits::{DeviceTrait, HostTrait};
    let inner = init()?;
    let (stream, new_handle) = match name {
        Some(device_name) => {
            let host = rodio::cpal::default_host();
            let device = host
                .output_devices()
                .map_err(|e| e.to_string())?
                .find(|d| d.name().ok().as_deref() == Some(device_name))
                .ok_or_else(|| format!("Output device not found: {}", device_name))?;
            OutputStream::try_from_device(&device).map_err(|e| e.to_string())?
        }
        None => OutputStream::try_default().map_err(|e| e.to_string())?,
    };
    Box::leak(Box::new(stream));

    let _seek_guard = inner.seek_lock.lock().map_err(|_| "lock error")?;
    let path = inner
        .current_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let was_paused = *inner.paused.lock().unwrap_or_else(|e| e.into_inner());
    let pos = position().max(0.0);
    clear_preload(inner);
    clear_tail(inner);
    clear_crossfade(inner);

    *inner.handle.lock().map_err(|_| "lock error")? = new_handle;

    if let Some(old) = inner.sink.lock().unwrap_or_else(|e| e.into_inner()).take() {
        old.stop();
    }

    if let Some(track_path) = path {
        let sink = build_sink(inner, &track_path, was_paused)?;
        let _ = sink.try_seek(Duration::from_secs_f64(pos));
        *inner.sink.lock().unwrap_or_else(|e| e.into_inner()) = Some(sink);
        *inner.base_secs.lock().unwrap_or_else(|e| e.into_inner()) = 0.0;
        *inner.seeking.lock().unwrap_or_else(|e| e.into_inner()) = false;
    }
    Ok(())
}

fn clear_preload(inner: &Inner) {
    *inner.preloaded.lock().unwrap_or_else(|e| e.into_inner()) = false;
    *inner.next_path.lock().unwrap_or_else(|e| e.into_inner()) = None;
    *inner
        .next_duration
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = 0.0;
}

fn clear_tail(inner: &Inner) {
    *inner
        .post_promote_tail
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = None;
}

fn clear_crossfade(inner: &Inner) {
    inner.fade_generation.fetch_add(1, Ordering::SeqCst);
    let old = inner
        .crossfade
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(state) = old {
        state.sink.stop();
    }
    *inner.sink_gain.lock().unwrap_or_else(|e| e.into_inner()) = 1.0;
    apply_volumes(inner);
}

fn set_crossfade_paused(inner: &Inner, paused: bool) {
    let guard = inner.crossfade.lock().unwrap_or_else(|e| e.into_inner());
    if let Some(state) = guard.as_ref() {
        if paused {
            state.sink.pause();
        } else {
            state.sink.play();
        }
    }
}

pub fn start_crossfade(
    next_path: &str,
    duration_secs: f64,
    fade_secs: f64,
    for_path: &str,
) -> Result<(), String> {
    let inner = init()?;
    let _seek_guard = inner.seek_lock.lock().map_err(|_| "lock error")?;
    let current = inner
        .current_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if current.as_deref() != Some(for_path) {
        return Err("track changed".into());
    }

    let fade = fade_secs.clamp(0.5, 30.0);
    let was_paused = *inner.paused.lock().unwrap_or_else(|e| e.into_inner());
    clear_preload(inner);
    clear_crossfade(inner);
    // Make sure the outgoing sink fades from full volume even if a previous
    // fade was interrupted part-way through.
    apply_volumes(inner);

    let source = SymphoniaSource::new(Path::new(next_path), gain_for_path(inner, next_path))?;
    let new_sink = {
        let handle = inner.handle.lock().map_err(|_| "lock error")?;
        let sink = Sink::try_new(&handle).map_err(|e| e.to_string())?;
        sink.set_volume(0.0);
        sink.append(source);
        if was_paused {
            sink.pause();
        }
        sink
    };

    let mut guard = inner.sink.lock().map_err(|_| "lock error")?;
    let Some(old_sink) = guard.replace(new_sink) else {
        // Should not happen (a current path implies a sink), but recover.
        drop(guard);
        *inner.sink_gain.lock().unwrap_or_else(|e| e.into_inner()) = 1.0;
        apply_volumes(inner);
        return Err("no active sink".into());
    };
    drop(guard);
    *inner.sink_gain.lock().unwrap_or_else(|e| e.into_inner()) = 0.0;

    let fade_id = inner.fade_generation.fetch_add(1, Ordering::SeqCst) + 1;
    *inner.crossfade.lock().unwrap_or_else(|e| e.into_inner()) = Some(CrossfadeState {
        generation: fade_id,
        sink: old_sink,
        gain: 1.0,
    });

    *inner.current_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(next_path.to_string());
    *inner
        .current_duration
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = duration_secs;
    *inner.base_secs.lock().unwrap_or_else(|e| e.into_inner()) = 0.0;
    *inner.seeking.lock().unwrap_or_else(|e| e.into_inner()) = false;
    clear_tail(inner);

    let total_steps = (fade / 0.04).ceil().max(1.0) as u32;
    let _ = std::thread::Builder::new()
        .name("lokalmusic-crossfade".into())
        .spawn(move || {
            let mut progress = 0.0f32;
            let step = 1.0 / total_steps as f32;
            loop {
                std::thread::sleep(Duration::from_millis(40));
                if inner.fade_generation.load(Ordering::SeqCst) != fade_id {
                    return;
                }
                if *inner.paused.lock().unwrap_or_else(|e| e.into_inner()) {
                    continue;
                }
                progress = (progress + step).min(1.0);
                let angle = progress * std::f32::consts::FRAC_PI_2;
                let in_gain = angle.sin();
                let out_gain = angle.cos();
                *inner.sink_gain.lock().unwrap_or_else(|e| e.into_inner()) = in_gain;
                {
                    let mut cf = inner.crossfade.lock().unwrap_or_else(|e| e.into_inner());
                    match cf.as_mut() {
                        Some(state) if state.generation == fade_id => {
                            state.gain = out_gain;
                        }
                        _ => return,
                    }
                }
                apply_volumes(inner);
                if progress >= 1.0 {
                    let old = {
                        let mut cf = inner.crossfade.lock().unwrap_or_else(|e| e.into_inner());
                        if cf.as_ref().map(|s| s.generation) == Some(fade_id) {
                            cf.take()
                        } else {
                            None
                        }
                    };
                    let Some(state) = old else {
                        return;
                    };
                    *inner.sink_gain.lock().unwrap_or_else(|e| e.into_inner()) = 1.0;
                    apply_volumes(inner);
                    state.sink.stop();
                    return;
                }
            }
        });
    Ok(())
}

fn rebuild_at(inner: &Inner, path: &str, secs: f64, was_paused: bool) -> Result<(), String> {
    clear_crossfade(inner);
    let mut guard = inner.sink.lock().map_err(|_| "lock error")?;
    if let Some(old) = guard.take() {
        old.stop();
    }
    let sink = build_sink(inner, path, was_paused)?;
    let _ = sink.try_seek(Duration::from_secs_f64(secs.max(0.0)));
    *guard = Some(sink);
    *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
    clear_tail(inner);
    *inner.seeking.lock().map_err(|_| "lock error")? = false;
    Ok(())
}

pub fn prepare(path: &str, secs: f64) -> Result<(), String> {
    let inner = init()?;
    let _seek_guard = inner.seek_lock.lock().map_err(|_| "lock error")?;
    clear_crossfade(inner);
    let mut guard = inner.sink.lock().map_err(|_| "lock error")?;
    if let Some(old) = guard.take() {
        old.stop();
    }
    let target = secs.max(0.0);
    let sink = build_sink(inner, path, true)?;
    if target > 0.0 {
        let _ = sink.try_seek(Duration::from_secs_f64(target));
    }
    *guard = Some(sink);
    *inner.paused.lock().map_err(|_| "lock error")? = true;
    *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
    *inner.seeking.lock().map_err(|_| "lock error")? = false;
    *inner.current_path.lock().map_err(|_| "lock error")? = Some(path.to_string());
    *inner.current_duration.lock().map_err(|_| "lock error")? = 0.0;
    clear_tail(inner);
    clear_preload(inner);
    drop(guard);
    set_playback(
        inner,
        MediaPlayback::Paused {
            progress: Some(MediaPosition(Duration::from_secs_f64(target))),
        },
    );
    Ok(())
}

pub fn play(path: &str) -> Result<(), String> {
    let inner = init()?;
    let _seek_guard = inner.seek_lock.lock().map_err(|_| "lock error")?;
    clear_crossfade(inner);
    let mut guard = inner.sink.lock().map_err(|_| "lock error")?;
    if let Some(old) = guard.take() {
        old.stop();
    }
    let sink = build_sink(inner, path, false)?;
    *guard = Some(sink);
    *inner.paused.lock().map_err(|_| "lock error")? = false;
    *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
    clear_tail(inner);
    *inner.current_path.lock().map_err(|_| "lock error")? = Some(path.to_string());
    *inner.current_duration.lock().map_err(|_| "lock error")? = 0.0;
    *inner.seeking.lock().map_err(|_| "lock error")? = false;
    clear_preload(inner);
    drop(guard);
    set_playback(
        inner,
        MediaPlayback::Playing {
            progress: Some(MediaPosition(Duration::ZERO)),
        },
    );
    Ok(())
}

pub fn preload_next(path: &str, duration_secs: f64, for_path: &str) -> Result<(), String> {
    let inner = init()?;
    let cur = inner
        .current_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if cur.as_deref() != Some(for_path) {
        return Ok(());
    }
    if *inner.preloaded.lock().map_err(|_| "lock error")? {
        return Ok(());
    }
    let source = SymphoniaSource::new(Path::new(path), gain_for_path(inner, path))?;
    let guard = inner.sink.lock().map_err(|_| "lock error")?;
    let Some(sink) = guard.as_ref() else {
        return Err("no active sink".into());
    };
    sink.append(source);
    *inner.preloaded.lock().map_err(|_| "lock error")? = true;
    *inner.next_path.lock().map_err(|_| "lock error")? = Some(path.to_string());
    *inner.next_duration.lock().map_err(|_| "lock error")? = duration_secs;
    Ok(())
}

pub fn discard_preload() {
    let Ok(inner) = init() else {
        return;
    };
    let Ok(_guard) = inner.seek_lock.lock() else {
        return;
    };
    if !*inner.preloaded.lock().unwrap_or_else(|e| e.into_inner()) {
        return;
    }
    let path = inner
        .current_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let Some(path) = path else {
        clear_preload(inner);
        return;
    };
    let pos = position().max(0.0);
    let was_paused = *inner.paused.lock().unwrap_or_else(|e| e.into_inner());
    clear_preload(inner);
    let _ = rebuild_at(inner, &path, pos, was_paused);
}

pub fn is_boundary_passed(for_path: &str) -> bool {
    let Ok(inner) = init() else {
        return false;
    };
    let cur = inner
        .current_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if cur.as_deref() != Some(for_path) {
        return false;
    }
    if inner
        .post_promote_tail
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .is_some()
    {
        return false;
    }
    let preloaded = *inner.preloaded.lock().unwrap_or_else(|e| e.into_inner());
    if !preloaded {
        return false;
    }
    let cur_dur = *inner
        .current_duration
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if cur_dur <= 0.0 {
        return false;
    }
    let Ok(guard) = inner.sink.lock() else {
        return false;
    };
    let Some(sink) = guard.as_ref() else {
        return false;
    };
    let base = *inner.base_secs.lock().unwrap_or_else(|e| e.into_inner());
    let pos = base + sink.get_pos().as_secs_f64();
    pos >= cur_dur
}

pub fn preloaded_path() -> Option<String> {
    let Ok(inner) = init() else {
        return None;
    };
    inner
        .next_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
}

pub fn promote_preloaded(for_path: &str) {
    let Ok(inner) = init() else {
        return;
    };
    let cur = inner
        .current_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    if cur.as_deref() != Some(for_path) {
        return;
    }
    if !*inner.preloaded.lock().unwrap_or_else(|e| e.into_inner()) {
        return;
    }
    let now_pos = {
        let Ok(guard) = inner.sink.lock() else {
            return;
        };
        match guard.as_ref() {
            Some(sink) => sink.get_pos().as_secs_f64(),
            None => return,
        }
    };
    let next_path = inner
        .next_path
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone();
    let next_dur = *inner
        .next_duration
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if let Some(p) = next_path {
        *inner.current_path.lock().unwrap_or_else(|e| e.into_inner()) = Some(p);
    }
    *inner
        .current_duration
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = next_dur;
    *inner
        .post_promote_tail
        .lock()
        .unwrap_or_else(|e| e.into_inner()) = Some(now_pos);
    clear_preload(inner);
}

pub fn set_current_duration(for_path: &str, secs: f64) {
    if let Ok(inner) = init() {
        let cur = inner
            .current_path
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if cur.as_deref() == Some(for_path) {
            *inner
                .current_duration
                .lock()
                .unwrap_or_else(|e| e.into_inner()) = secs;
        }
    }
}

fn pause_inner(inner: &Inner) -> Result<(), String> {
    let guard = inner.sink.lock().map_err(|_| "lock error")?;
    let Some(sink) = guard.as_ref() else {
        return Ok(());
    };
    let mut paused = inner.paused.lock().map_err(|_| "lock error")?;
    if !*paused {
        sink.pause();
        set_crossfade_paused(inner, true);
        *paused = true;
        drop(paused);
        drop(guard);
        let pos = position();
        set_playback(
            inner,
            MediaPlayback::Paused {
                progress: Some(MediaPosition(Duration::from_secs_f64(pos.max(0.0)))),
            },
        );
    }
    Ok(())
}

fn unpause_inner(inner: &Inner) -> Result<(), String> {
    let guard = inner.sink.lock().map_err(|_| "lock error")?;
    let Some(sink) = guard.as_ref() else {
        return Ok(());
    };
    let mut paused = inner.paused.lock().map_err(|_| "lock error")?;
    if *paused {
        sink.play();
        set_crossfade_paused(inner, false);
        *paused = false;
        drop(paused);
        drop(guard);
        let pos = position();
        set_playback(
            inner,
            MediaPlayback::Playing {
                progress: Some(MediaPosition(Duration::from_secs_f64(pos.max(0.0)))),
            },
        );
    }
    Ok(())
}

fn toggle_pause_inner(inner: &Inner) -> Result<bool, String> {
    let guard = inner.sink.lock().map_err(|_| "lock error")?;
    let Some(sink) = guard.as_ref() else {
        return Ok(false);
    };
    let mut paused = inner.paused.lock().map_err(|_| "lock error")?;
    if *paused {
        sink.play();
        set_crossfade_paused(inner, false);
        *paused = false;
    } else {
        sink.pause();
        set_crossfade_paused(inner, true);
        *paused = true;
    }
    let now_paused = *paused;
    drop(paused);
    drop(guard);
    let progress = Some(MediaPosition(Duration::from_secs_f64(position().max(0.0))));
    if now_paused {
        set_playback(inner, MediaPlayback::Paused { progress });
    } else {
        set_playback(inner, MediaPlayback::Playing { progress });
    }
    Ok(now_paused)
}

pub fn toggle_pause() -> Result<bool, String> {
    let inner = init()?;
    toggle_pause_inner(inner)
}

fn stop_inner(inner: &Inner) -> Result<(), String> {
    let _seek_guard = inner.seek_lock.lock().map_err(|_| "lock error")?;
    clear_crossfade(inner);
    let mut guard = inner.sink.lock().map_err(|_| "lock error")?;
    if let Some(sink) = guard.take() {
        sink.stop();
    }
    drop(guard);
    inner.sleep_generation.fetch_add(1, Ordering::SeqCst);
    *inner.sleep_gain.lock().map_err(|_| "lock error")? = 1.0;
    *inner.sink_gain.lock().map_err(|_| "lock error")? = 1.0;
    *inner.paused.lock().map_err(|_| "lock error")? = false;
    *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
    clear_tail(inner);
    *inner.current_path.lock().map_err(|_| "lock error")? = None;
    *inner.current_duration.lock().map_err(|_| "lock error")? = 0.0;
    *inner.seeking.lock().map_err(|_| "lock error")? = false;
    clear_preload(inner);
    set_playback(inner, MediaPlayback::Stopped);
    Ok(())
}

pub fn stop() -> Result<(), String> {
    let inner = init()?;
    let res = stop_inner(inner);
    crate::visualizer::clear();
    res
}

/// Fade the current output down to silence over `duration_secs`, then stop
/// playback. The user's master volume is left untouched so the next track
/// starts at the normal level.
pub fn sleep_fade_out(duration_secs: f64) -> Result<(), String> {
    let inner = init()?;
    let duration = if duration_secs.is_finite() {
        duration_secs.clamp(0.0, 600.0)
    } else {
        0.0
    };
    let generation = inner.sleep_generation.fetch_add(1, Ordering::SeqCst) + 1;
    let start_gain = *inner.sleep_gain.lock().unwrap_or_else(|e| e.into_inner());
    let start = std::time::Instant::now();
    loop {
        if inner.sleep_generation.load(Ordering::SeqCst) != generation {
            return Ok(());
        }
        let progress = if duration <= 0.0 {
            1.0
        } else {
            (start.elapsed().as_secs_f64() / duration).clamp(0.0, 1.0)
        };
        *inner.sleep_gain.lock().unwrap_or_else(|e| e.into_inner()) =
            start_gain * (1.0 - progress as f32);
        apply_volumes(inner);
        if progress >= 1.0 {
            break;
        }
        std::thread::sleep(Duration::from_millis(25));
    }
    if inner.sleep_generation.load(Ordering::SeqCst) != generation {
        return Ok(());
    }
    let result = stop_inner(inner);
    crate::visualizer::clear();
    result
}

/// Abort an in-progress sleep fade and return audio to the normal volume.
pub fn cancel_sleep_fade() {
    let Ok(inner) = init() else {
        return;
    };
    inner.sleep_generation.fetch_add(1, Ordering::SeqCst);
    *inner.sleep_gain.lock().unwrap_or_else(|e| e.into_inner()) = 1.0;
    apply_volumes(inner);
}

fn set_volume_inner(inner: &Inner, vol: f32) -> Result<(), String> {
    let clamped = vol.clamp(0.0, 1.0);
    *inner.volume.lock().map_err(|_| "lock error")? = clamped;
    apply_volumes(inner);
    mpris_send(inner, MprisCmd::Volume(clamped as f64));
    Ok(())
}

pub fn set_volume(vol: f32) -> Result<(), String> {
    let inner = init()?;
    set_volume_inner(inner, vol)
}

fn seek_inner(inner: &Inner, secs: f64) -> Result<(), String> {
    let mut secs = secs.max(0.0);
    let duration = *inner
        .current_duration
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    if duration > 0.0 {
        secs = secs.min(duration);
    }
    let target = Duration::from_secs_f64(secs);
    let _seek_guard = inner.seek_lock.lock().map_err(|_| "lock error")?;
    *inner.seeking.lock().map_err(|_| "lock error")? = true;
    // While the seek is in flight, report the destination rather than the old
    // (or zero) sink position so UI polling does not jump backwards.
    *inner.base_secs.lock().map_err(|_| "lock error")? = secs;
    let was_paused = *inner.paused.lock().map_err(|_| "lock error")?;
    clear_preload(inner);
    clear_tail(inner);
    clear_crossfade(inner);

    let res = {
        let guard = inner.sink.lock().map_err(|_| "lock error")?;
        if let Some(sink) = guard.as_ref() {
            sink.try_seek(target).is_ok()
        } else {
            false
        }
    };

    if res {
        *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
        if was_paused {
            if let Ok(guard) = inner.sink.lock() {
                if let Some(sink) = guard.as_ref() {
                    sink.pause();
                }
            }
        }
        *inner.seeking.lock().map_err(|_| "lock error")? = false;
        let progress = Some(MediaPosition(target));
        let state = if was_paused {
            MediaPlayback::Paused { progress }
        } else {
            MediaPlayback::Playing { progress }
        };
        set_playback(inner, state);
        return Ok(());
    }

    let path = inner.current_path.lock().map_err(|_| "lock error")?.clone();
    let Some(path) = path else {
        *inner.seeking.lock().map_err(|_| "lock error")? = false;
        *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
        return Ok(());
    };

    if let Err(e) = rebuild_at(inner, &path, secs, was_paused) {
        *inner.seeking.lock().map_err(|_| "lock error")? = false;
        *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
        return Err(e);
    }
    let progress = Some(MediaPosition(target));
    let state = if was_paused {
        MediaPlayback::Paused { progress }
    } else {
        MediaPlayback::Playing { progress }
    };
    set_playback(inner, state);
    Ok(())
}

pub fn seek(secs: f64) -> Result<(), String> {
    let inner = init()?;
    seek_inner(inner, secs)
}

static SEEK_TX: OnceLock<Sender<f64>> = OnceLock::new();

pub fn queue_seek(secs: f64) {
    let tx = SEEK_TX.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<f64>();
        let _ = std::thread::Builder::new()
            .name("lokalmusic-seek".into())
            .spawn(move || {
                while let Ok(first) = rx.recv() {
                    let mut latest = first;
                    while let Ok(next) = rx.try_recv() {
                        latest = next;
                    }
                    let _ = seek(latest);
                }
            });
        tx
    });
    let _ = tx.send(secs);
}

pub fn update_metadata(
    title: &str,
    artist: &str,
    album: &str,
    duration_secs: u64,
    cover_path: Option<String>,
) {
    let Ok(inner) = init() else {
        return;
    };
    let cover_url = cover_path.and_then(|p| {
        if p.starts_with('/') {
            Some(format!("file://{}", p.replace(' ', "%20")))
        } else {
            Some(format!("file://{}", p))
        }
    });
    mpris_send(
        inner,
        MprisCmd::Metadata {
            title: title.to_string(),
            artist: artist.to_string(),
            album: album.to_string(),
            duration: Duration::from_secs(duration_secs),
            cover_url,
        },
    );
}

pub fn position() -> f64 {
    let Ok(inner) = init() else {
        return 0.0;
    };
    if *inner.seeking.lock().unwrap_or_else(|e| e.into_inner()) {
        return *inner.base_secs.lock().unwrap_or_else(|e| e.into_inner());
    }
    let Ok(guard) = inner.sink.lock() else {
        return 0.0;
    };
    let Some(sink) = guard.as_ref() else {
        return 0.0;
    };
    let raw = sink.get_pos().as_secs_f64();
    {
        let mut tail = inner
            .post_promote_tail
            .lock()
            .unwrap_or_else(|e| e.into_inner());
        if let Some(t) = *tail {
            if (raw - t).abs() <= 0.35 {
                return 0.0;
            }
            *tail = None;
        }
    }
    let base = *inner.base_secs.lock().unwrap_or_else(|e| e.into_inner());
    let cur = *inner
        .current_duration
        .lock()
        .unwrap_or_else(|e| e.into_inner());
    let mut pos = base + raw;
    if pos < 0.0 {
        pos = 0.0;
    }
    if cur > 0.0 && pos > cur {
        pos = cur;
    }
    pos
}

pub fn is_finished() -> bool {
    let Ok(inner) = init() else {
        return false;
    };
    if *inner.seeking.lock().unwrap_or_else(|e| e.into_inner()) {
        return false;
    }
    let Ok(guard) = inner.sink.lock() else {
        return false;
    };
    let Some(sink) = guard.as_ref() else {
        return false;
    };
    sink.empty()
}

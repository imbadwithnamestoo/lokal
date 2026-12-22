use crate::symphonia_source::SymphoniaSource;
use rodio::{OutputStream, OutputStreamHandle, Sink};
use std::path::Path;
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

struct Inner {
    handle: OutputStreamHandle,
    sink: Mutex<Option<Sink>>,
    paused: Mutex<bool>,
    current_path: Mutex<Option<String>>,
    base_secs: Mutex<f64>,
    volume: Mutex<f32>,
    seeking: Mutex<bool>,
}

static PLAYER: OnceLock<Inner> = OnceLock::new();

fn init() -> Result<&'static Inner, String> {
    if let Some(inner) = PLAYER.get() {
        return Ok(inner);
    }
    let (stream, handle) = OutputStream::try_default().map_err(|e| e.to_string())?;
    Box::leak(Box::new(stream));
    let inner = Inner {
        handle,
        sink: Mutex::new(None),
        paused: Mutex::new(false),
        current_path: Mutex::new(None),
        base_secs: Mutex::new(0.0),
        volume: Mutex::new(0.75),
        seeking: Mutex::new(false),
    };
    let _ = PLAYER.set(inner);
    Ok(PLAYER.get().unwrap())
}

fn build_sink(inner: &Inner, path: &str, start_paused: bool) -> Result<Sink, String> {
    let source = SymphoniaSource::new(Path::new(path))?;
    let sink = Sink::try_new(&inner.handle).map_err(|e| e.to_string())?;
    let vol = *inner.volume.lock().unwrap_or_else(|e| e.into_inner());
    sink.set_volume(vol);
    sink.append(source);
    if start_paused {
        sink.pause();
    }
    Ok(sink)
}

pub fn play(path: &str) -> Result<(), String> {
    let inner = init()?;
    let mut guard = inner.sink.lock().map_err(|_| "lock error")?;
    if let Some(old) = guard.take() {
        old.stop();
    }
    let sink = build_sink(inner, path, false)?;
    *guard = Some(sink);
    *inner.paused.lock().map_err(|_| "lock error")? = false;
    *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
    *inner.current_path.lock().map_err(|_| "lock error")? = Some(path.to_string());
    Ok(())
}

pub fn toggle_pause() -> Result<bool, String> {
    let inner = init()?;
    let guard = inner.sink.lock().map_err(|_| "lock error")?;
    let Some(sink) = guard.as_ref() else {
        return Ok(false);
    };
    let mut paused = inner.paused.lock().map_err(|_| "lock error")?;
    if *paused {
        sink.play();
        *paused = false;
    } else {
        sink.pause();
        *paused = true;
    }
    Ok(*paused)
}

pub fn stop() -> Result<(), String> {
    let inner = init()?;
    let mut guard = inner.sink.lock().map_err(|_| "lock error")?;
    if let Some(sink) = guard.take() {
        sink.stop();
    }
    *inner.paused.lock().map_err(|_| "lock error")? = false;
    *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
    *inner.current_path.lock().map_err(|_| "lock error")? = None;
    Ok(())
}

pub fn set_volume(vol: f32) -> Result<(), String> {
    let inner = init()?;
    let clamped = vol.clamp(0.0, 1.0);
    *inner.volume.lock().map_err(|_| "lock error")? = clamped;
    let guard = inner.sink.lock().map_err(|_| "lock error")?;
    if let Some(sink) = guard.as_ref() {
        sink.set_volume(clamped);
    }
    Ok(())
}

pub fn seek(secs: u64) -> Result<(), String> {
    let inner = init()?;
    *inner.seeking.lock().map_err(|_| "lock error")? = true;
    let was_paused = *inner.paused.lock().map_err(|_| "lock error")?;

    let res = {
        let guard = inner.sink.lock().map_err(|_| "lock error")?;
        if let Some(sink) = guard.as_ref() {
            sink.try_seek(Duration::from_secs(secs)).is_ok()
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
        return Ok(());
    }

    let path = inner.current_path.lock().map_err(|_| "lock error")?.clone();
    let Some(path) = path else {
        *inner.seeking.lock().map_err(|_| "lock error")? = false;
        return Ok(());
    };

    let mut guard = inner.sink.lock().map_err(|_| "lock error")?;
    if let Some(old) = guard.take() {
        old.stop();
    }
    let sink = build_sink(inner, &path, was_paused)?;
    let _ = sink.try_seek(Duration::from_secs(secs));
    *guard = Some(sink);
    *inner.base_secs.lock().map_err(|_| "lock error")? = 0.0;
    *inner.seeking.lock().map_err(|_| "lock error")? = false;
    Ok(())
}

pub fn position() -> f64 {
    let Ok(inner) = init() else { return 0.0; };
    if *inner.seeking.lock().unwrap_or_else(|e| e.into_inner()) {
        return *inner.base_secs.lock().unwrap_or_else(|e| e.into_inner());
    }
    let Ok(guard) = inner.sink.lock() else { return 0.0; };
    let Some(sink) = guard.as_ref() else { return 0.0; };
    let base = *inner.base_secs.lock().unwrap_or_else(|e| e.into_inner());
    base + sink.get_pos().as_secs_f64()
}

pub fn is_finished() -> bool {
    let Ok(inner) = init() else { return false; };
    if *inner.seeking.lock().unwrap_or_else(|e| e.into_inner()) {
        return false;
    }
    let Ok(guard) = inner.sink.lock() else { return false; };
    let Some(sink) = guard.as_ref() else { return false; };
    sink.empty()
}
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::Duration;
use tauri::{AppHandle, Emitter};

use crate::library;
use crate::player;

struct WatchHandle {
    stop: Arc<AtomicBool>,
    root: PathBuf,
}

static WATCH: OnceLock<Mutex<Option<WatchHandle>>> = OnceLock::new();

fn watch_lock() -> &'static Mutex<Option<WatchHandle>> {
    WATCH.get_or_init(|| Mutex::new(None))
}

pub fn stop() {
    let handle = watch_lock()
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .take();
    if let Some(handle) = handle {
        handle.stop.store(true, Ordering::SeqCst);
    }
}

fn wait_or_stop(stop: &AtomicBool, duration: Duration) -> bool {
    let step = Duration::from_millis(200);
    let mut waited = Duration::ZERO;
    while waited < duration {
        if stop.load(Ordering::SeqCst) {
            return true;
        }
        std::thread::sleep(step);
        waited += step;
    }
    stop.load(Ordering::SeqCst)
}

pub fn configure(app: AppHandle, enabled: bool, root: Option<PathBuf>, cache_dir: PathBuf) {
    if !enabled {
        stop();
        return;
    }
    let Some(root) = root.filter(|path| !path.as_os_str().is_empty()) else {
        stop();
        return;
    };
    {
        let mut guard = watch_lock().lock().unwrap_or_else(|e| e.into_inner());
        if guard
            .as_ref()
            .is_some_and(|handle| handle.root == root)
        {
            return;
        }
        if let Some(old) = guard.take() {
            old.stop.store(true, Ordering::SeqCst);
        }
    }
    let stop = Arc::new(AtomicBool::new(false));
    {
        let mut guard = watch_lock().lock().unwrap_or_else(|e| e.into_inner());
        *guard = Some(WatchHandle {
            stop: stop.clone(),
            root: root.clone(),
        });
    }

    let _ = std::thread::Builder::new()
        .name("lokalmusic-library-watch".into())
        .spawn(move || watch_loop(app, root, cache_dir, stop));
}

fn watch_loop(app: AppHandle, root: PathBuf, cache_dir: PathBuf, stop: Arc<AtomicBool>) {
    let covers = cache_dir.join("covers");
    let mut last: Option<Vec<library::FileStamp>> = None;
    let mut first_poll = true;

    loop {
        if wait_or_stop(&stop, Duration::from_secs(if first_poll { 1 } else { 2 })) {
            return;
        }
        first_poll = false;
        let current = library::snapshot(&root);
        if last.as_deref() == Some(current.as_slice()) {
            continue;
        }

        // Debounce briefly so partial copies or multi-file imports settle.
        let mut stable = current;
        for _ in 0..5 {
            if wait_or_stop(&stop, Duration::from_millis(300)) {
                return;
            }
            let next = library::snapshot(&root);
            if next == stable {
                break;
            }
            stable = next;
        }

        let previous = library::load_cache(&cache_dir).unwrap_or_default();
        let result = library::scan_dir_task(&root, Path::new(&covers), &previous, |_| {});
        if stop.load(Ordering::SeqCst) {
            return;
        }
        match result {
            Ok(outcome) => {
                library::save_cache(&cache_dir, &outcome.tracks);
                player::clear_replaygain_cache();
                let _ = app.emit("library:updated", &outcome.tracks);
                last = Some(stable);
            }
            Err(error) if error == "cancelled" || error.contains("already running") => {
                // A manual scan was running; keep the old baseline and retry.
            }
            Err(_) => {
                last = Some(stable);
            }
        }
    }
}

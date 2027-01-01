use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;
use tauri::menu::{Menu, MenuItem, PredefinedMenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{AppHandle, Emitter, Manager};

static MINIMIZE_TO_TRAY: AtomicBool = AtomicBool::new(true);
static HIDDEN_BY_MINIMIZE: AtomicBool = AtomicBool::new(false);

pub fn set_minimize_to_tray(app: &AppHandle, enabled: bool) {
    MINIMIZE_TO_TRAY.store(enabled, Ordering::SeqCst);
    if !enabled {
        HIDDEN_BY_MINIMIZE.store(false, Ordering::SeqCst);
    }
    if let Some(tray) = app.tray_by_id("lokalmusic-tray") {
        let _ = tray.set_visible(enabled);
    }
}

pub fn setup(app: &AppHandle, minimize_to_tray: bool) {
    MINIMIZE_TO_TRAY.store(minimize_to_tray, Ordering::SeqCst);
    match build_tray(app) {
        Ok(()) => {
            if let Some(tray) = app.tray_by_id("lokalmusic-tray") {
                let _ = tray.set_visible(minimize_to_tray);
            }
        }
        Err(e) => eprintln!("Failed to create tray icon: {e}"),
    }
    start_minimize_watcher(app.clone());
}

fn build_tray(app: &AppHandle) -> tauri::Result<()> {
    let toggle = MenuItem::with_id(app, "toggle", "Show / Hide Lokal Music", true, None::<&str>)?;
    let play_pause = MenuItem::with_id(app, "play_pause", "Play / Pause", true, None::<&str>)?;
    let prev = MenuItem::with_id(app, "prev", "Previous Track", true, None::<&str>)?;
    let next = MenuItem::with_id(app, "next", "Next Track", true, None::<&str>)?;
    let separator = PredefinedMenuItem::separator(app)?;
    let quit = MenuItem::with_id(app, "quit", "Quit Lokal Music", true, None::<&str>)?;
    let menu = Menu::with_items(
        app,
        &[&toggle, &play_pause, &prev, &next, &separator, &quit],
    )?;

    let mut builder = TrayIconBuilder::with_id("lokalmusic-tray")
        .tooltip("Lokal Music")
        .menu(&menu)
        .show_menu_on_left_click(true)
        .on_menu_event(|app, event| match event.id().as_ref() {
            "toggle" => toggle_window(app),
            "play_pause" => {
                let _ = app.emit("tray:play-pause", ());
            }
            "prev" => {
                let _ = app.emit("tray:prev", ());
            }
            "next" => {
                let _ = app.emit("tray:next", ());
            }
            "quit" => app.exit(0),
            _ => {}
        })
        .on_tray_icon_event(|tray, event| {
            if let TrayIconEvent::DoubleClick {
                button: MouseButton::Left,
                ..
            }
            | TrayIconEvent::Click {
                button: MouseButton::Left,
                button_state: MouseButtonState::Up,
                ..
            } = event
            {
                show_window(tray.app_handle());
            }
        });

    if let Some(icon) = app.default_window_icon() {
        builder = builder.icon(icon.clone());
    } else if let Ok(icon) = tauri::image::Image::from_bytes(include_bytes!("../icons/32x32.png")) {
        builder = builder.icon(icon);
    }

    builder.build(app)?;
    Ok(())
}

fn toggle_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let visible = window.is_visible().unwrap_or(false);
    let minimized = window.is_minimized().unwrap_or(false);
    if visible && !minimized {
        let _ = window.hide();
    } else {
        show_window(app);
    }
}

pub(crate) fn show_window(app: &AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    HIDDEN_BY_MINIMIZE.store(false, Ordering::SeqCst);
    let _ = window.show();
    let _ = window.unminimize();
    let _ = window.set_focus();
}

fn start_minimize_watcher(app: AppHandle) {
    tauri::async_runtime::spawn(async move {
        loop {
            tokio::time::sleep(Duration::from_millis(200)).await;
            if !MINIMIZE_TO_TRAY.load(Ordering::SeqCst) {
                HIDDEN_BY_MINIMIZE.store(false, Ordering::SeqCst);
                continue;
            }
            let Some(window) = app.get_webview_window("main") else {
                continue;
            };
            if window.is_minimized().unwrap_or(false) {
                if !HIDDEN_BY_MINIMIZE.swap(true, Ordering::SeqCst) {
                    let _ = window.hide();
                }
            } else {
                HIDDEN_BY_MINIMIZE.store(false, Ordering::SeqCst);
            }
        }
    });
}

use serde::Serialize;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

#[cfg(target_os = "linux")]
use std::os::unix::fs::PermissionsExt;
#[cfg(target_os = "linux")]
use std::process::Stdio;
use tauri::Manager;

const BINARY_NAME: &str = "lokalmusic";
const DESKTOP_FILE_NAME: &str = "lokalmusic.desktop";
const ICON_FILE_NAME: &str = "lokalmusic.png";
const ICON_NAME: &str = "lokalmusic";

#[cfg(target_os = "linux")]
const ICON_FILES: [(&str, &[u8]); 5] = [
    ("32x32", include_bytes!("../icons/32x32.png")),
    ("64x64", include_bytes!("../icons/64x64.png")),
    ("128x128", include_bytes!("../icons/128x128.png")),
    ("256x256", include_bytes!("../icons/128x128@2x.png")),
    ("512x512", include_bytes!("../icons/icon.png")),
];

static PENDING_PURGE: Mutex<Vec<PathBuf>> = Mutex::new(Vec::new());

#[derive(Serialize, Clone)]
pub struct InstallStatus {
    supported: bool,
    installed: bool,
    has_artifacts: bool,
    is_dev_build: bool,
    running_installed: bool,
    binary_path: String,
    desktop_entry_path: String,
    icon_path: String,
    data_dir: String,
    cache_dir: String,
}

#[cfg(not(target_os = "linux"))]
fn unsupported_status() -> InstallStatus {
    InstallStatus {
        supported: false,
        installed: false,
        has_artifacts: false,
        is_dev_build: cfg!(dev),
        running_installed: false,
        binary_path: String::new(),
        desktop_entry_path: String::new(),
        icon_path: String::new(),
        data_dir: String::new(),
        cache_dir: String::new(),
    }
}

/// Deletes application data that was queued during uninstall. This runs after
/// the event loop exits so a still-running app cannot recreate its cache files.
pub fn purge_pending_data() {
    let Ok(mut pending) = PENDING_PURGE.lock() else {
        return;
    };
    for path in pending.drain(..) {
        if path.is_dir() {
            let _ = std::fs::remove_dir_all(&path);
        } else if path.exists() {
            let _ = std::fs::remove_file(&path);
        }
    }
}

/// Queues all application-owned data directories for deletion after shutdown
/// and closes the app so no in-memory state can be flushed back to disk.
pub fn purge_all_data_and_exit(app: &tauri::AppHandle) {
    let mut data_paths: Vec<PathBuf> = Vec::new();
    for result in [
        app.path().app_cache_dir(),
        app.path().app_config_dir(),
        app.path().app_data_dir(),
        app.path().app_local_data_dir(),
    ] {
        if let Ok(path) = result {
            if path.exists() {
                data_paths.push(path);
            }
        }
    }
    data_paths.sort();
    data_paths.dedup();
    if !data_paths.is_empty() {
        if let Ok(mut pending) = PENDING_PURGE.lock() {
            pending.extend(data_paths);
        }
    }

    let handle = app.clone();
    tauri::async_runtime::spawn(async move {
        tokio::time::sleep(std::time::Duration::from_millis(350)).await;
        handle.exit(0);
    });
}

#[cfg(target_os = "linux")]
struct LinuxPaths {
    bin: PathBuf,
    apps_dir: PathBuf,
    desktop: PathBuf,
    icons_dir: PathBuf,
    icons: Vec<(PathBuf, &'static [u8])>,
    icon_preview: PathBuf,
}

#[cfg(target_os = "linux")]
fn linux_paths(app: &tauri::AppHandle) -> Result<LinuxPaths, String> {
    let home = app
        .path()
        .home_dir()
        .map_err(|e| format!("Could not resolve home directory: {e}"))?;
    let data_dir = app
        .path()
        .data_dir()
        .unwrap_or_else(|_| home.join(".local").join("share"));
    let bin_dir = std::env::var_os("XDG_BIN_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| home.join(".local").join("bin"));

    let apps_dir = data_dir.join("applications");
    let desktop = apps_dir.join(DESKTOP_FILE_NAME);
    let icons_dir = data_dir.join("icons").join("hicolor");
    let icons = ICON_FILES
        .iter()
        .map(|(size, bytes)| {
            (
                icons_dir.join(size).join("apps").join(ICON_FILE_NAME),
                *bytes,
            )
        })
        .collect();
    let icon_preview = icons_dir.join("256x256").join("apps").join(ICON_FILE_NAME);

    Ok(LinuxPaths {
        bin: bin_dir.join(BINARY_NAME),
        apps_dir,
        desktop,
        icons_dir,
        icons,
        icon_preview,
    })
}

#[cfg(target_os = "linux")]
fn install_source_path() -> Result<PathBuf, String> {
    // When running from an AppImage, `/proc/self/exe` points into a temporary
    // mount that disappears on exit. Copy the AppImage file itself instead.
    if let Some(appimage) = std::env::var_os("APPIMAGE") {
        let path = PathBuf::from(appimage);
        if path.is_file() {
            return Ok(path);
        }
    }
    let exe = std::env::current_exe()
        .map_err(|e| format!("Could not resolve the running executable: {e}"))?;
    if exe.is_file() {
        return Ok(exe);
    }
    // After uninstalling while still running, the original binary path no
    // longer exists but /proc/self/exe still gives access to the running image.
    let proc_exe = PathBuf::from("/proc/self/exe");
    if proc_exe.is_file() {
        Ok(proc_exe)
    } else {
        Err(format!(
            "The running executable could not be found at {}",
            exe.display()
        ))
    }
}

#[cfg(target_os = "linux")]
fn is_running_installed(paths: &LinuxPaths) -> bool {
    let Ok(source) = install_source_path() else {
        return false;
    };
    let (Ok(source), Ok(installed)) = (source.canonicalize(), paths.bin.canonicalize()) else {
        return false;
    };
    source == installed
}

#[cfg(target_os = "linux")]
fn write_atomic(path: &Path, bytes: &[u8]) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }
    let temp = path.with_file_name(format!(
        ".{}.tmp.{}",
        path.file_name()
            .and_then(|name| name.to_str())
            .unwrap_or("lokalmusic"),
        std::process::id()
    ));
    std::fs::write(&temp, bytes)
        .map_err(|e| format!("Could not write {}: {e}", temp.display()))?;
    if let Err(e) = std::fs::rename(&temp, path) {
        let _ = std::fs::remove_file(&temp);
        return Err(format!("Could not write {}: {e}", path.display()));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn install_binary(source: &Path, destination: &Path) -> Result<(), String> {
    let source_is_proc = source == Path::new("/proc/self/exe");
    if !source_is_proc {
        if let (Ok(source_real), Ok(dest_real)) = (source.canonicalize(), destination.canonicalize())
        {
            if source_real == dest_real {
                return Ok(());
            }
        }
    }

    if let Some(parent) = destination.parent() {
        std::fs::create_dir_all(parent)
            .map_err(|e| format!("Could not create {}: {e}", parent.display()))?;
    }

    let temp = destination.with_file_name(format!(
        ".{BINARY_NAME}.install.{}",
        std::process::id()
    ));
    let _ = std::fs::remove_file(&temp);
    std::fs::copy(source, &temp)
        .map_err(|e| format!("Could not copy the app to {}: {e}", temp.display()))?;

    let result = (|| -> std::io::Result<()> {
        let mut permissions = std::fs::metadata(&temp)?.permissions();
        permissions.set_mode(0o755);
        std::fs::set_permissions(&temp, permissions)?;
        std::fs::rename(&temp, destination)?;
        Ok(())
    })();

    if let Err(e) = result {
        let _ = std::fs::remove_file(&temp);
        return Err(format!(
            "Could not install the app to {}: {e}",
            destination.display()
        ));
    }
    Ok(())
}

#[cfg(target_os = "linux")]
fn desktop_exec_path(path: &Path) -> String {
    let escaped = path.to_string_lossy().replace('%', "%%");
    let needs_quotes = escaped.chars().any(|c| {
        c.is_whitespace()
            || matches!(
                c,
                '"' | '\'' | '\\' | '$' | '`' | ';' | '&' | '|' | '<' | '>' | '(' | ')' | '#' | '~' | '*'
            )
    });
    if !needs_quotes {
        return escaped;
    }
    let mut quoted = String::from("\"");
    for ch in escaped.chars() {
        if matches!(ch, '"' | '\\' | '$' | '`') {
            quoted.push('\\');
        }
        quoted.push(ch);
    }
    quoted.push('"');
    quoted
}

#[cfg(target_os = "linux")]
fn desktop_entry(binary: &Path) -> String {
    let exec = desktop_exec_path(binary);
    format!(
        "[Desktop Entry]\n\
         Type=Application\n\
         Version=1.0\n\
         Name=Lokal Music\n\
         Comment=Lightweight local music player\n\
         Exec={exec}\n\
         Icon={ICON_NAME}\n\
         Terminal=false\n\
         Categories=AudioVideo;Audio;Player;\n\
         Keywords=music;player;audio;local;\n\
         StartupNotify=true\n\
         StartupWMClass=lokalmusic\n"
    )
}

#[cfg(target_os = "linux")]
fn refresh_desktop_caches(paths: &LinuxPaths) {
    let _ = std::process::Command::new("update-desktop-database")
        .arg(&paths.apps_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();
    let _ = std::process::Command::new("gtk-update-icon-cache")
        .arg("-f")
        .arg("-t")
        .arg(&paths.icons_dir)
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status();

    if std::env::var("XDG_CURRENT_DESKTOP")
        .map(|value| value.to_ascii_uppercase().contains("KDE"))
        .unwrap_or(false)
    {
        for tool in ["kbuildsycoca6", "kbuildsycoca5"] {
            if std::process::Command::new(tool)
                .arg("--noincremental")
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .is_ok()
            {
                break;
            }
        }
    }
}

#[cfg(target_os = "linux")]
fn remove_file_if_present(path: &Path, errors: &mut Vec<String>) {
    match std::fs::remove_file(path) {
        Ok(()) => {}
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => errors.push(format!("Could not remove {}: {e}", path.display())),
    }
}

#[cfg(target_os = "linux")]
fn build_status(app: &tauri::AppHandle) -> Result<InstallStatus, String> {
    let paths = linux_paths(app)?;
    let has_desktop = paths.desktop.is_file();
    let has_binary = paths.bin.is_file();
    let has_any_icon = paths.icons.iter().any(|(path, _)| path.is_file());
    let has_all_icons = paths.icons.iter().all(|(path, _)| path.is_file());

    let data_dir = app.path().app_data_dir().ok();
    let cache_dir = app.path().app_cache_dir().ok();

    Ok(InstallStatus {
        supported: true,
        installed: has_desktop && has_binary && has_all_icons,
        has_artifacts: has_desktop || has_binary || has_any_icon,
        is_dev_build: cfg!(dev),
        running_installed: is_running_installed(&paths),
        binary_path: paths.bin.to_string_lossy().into_owned(),
        desktop_entry_path: paths.desktop.to_string_lossy().into_owned(),
        icon_path: paths.icon_preview.to_string_lossy().into_owned(),
        data_dir: data_dir
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
        cache_dir: cache_dir
            .map(|p| p.to_string_lossy().into_owned())
            .unwrap_or_default(),
    })
}

#[tauri::command]
pub fn get_install_status(app: tauri::AppHandle) -> Result<InstallStatus, String> {
    #[cfg(target_os = "linux")]
    {
        build_status(&app)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        Ok(unsupported_status())
    }
}

#[tauri::command]
pub fn install_app(app: tauri::AppHandle) -> Result<InstallStatus, String> {
    #[cfg(target_os = "linux")]
    {
        if cfg!(dev) {
            return Err(
                "Desktop install requires a release build. Run `npm run tauri build` and install from the built app."
                    .into(),
            );
        }

        let paths = linux_paths(&app)?;
        let source = install_source_path()?;

        for (icon_path, bytes) in &paths.icons {
            write_atomic(icon_path, bytes)?;
        }
        install_binary(&source, &paths.bin)?;
        write_atomic(&paths.desktop, desktop_entry(&paths.bin).as_bytes())?;
        refresh_desktop_caches(&paths);

        build_status(&app)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = app;
        Err("Desktop install is only supported on Linux.".into())
    }
}

#[tauri::command]
pub fn uninstall_app(
    app: tauri::AppHandle,
    remove_data: Option<bool>,
) -> Result<InstallStatus, String> {
    #[cfg(target_os = "linux")]
    {
        let paths = linux_paths(&app)?;
        let mut errors = Vec::new();

        remove_file_if_present(&paths.desktop, &mut errors);
        for (icon_path, _) in &paths.icons {
            remove_file_if_present(icon_path, &mut errors);
        }
        remove_file_if_present(&paths.bin, &mut errors);

        refresh_desktop_caches(&paths);

        if !errors.is_empty() {
            return Err(errors.join("\n"));
        }

        if remove_data.unwrap_or(false) {
            purge_all_data_and_exit(&app);
        }

        build_status(&app)
    }
    #[cfg(not(target_os = "linux"))]
    {
        let _ = (app, remove_data);
        Err("Desktop uninstall is only supported on Linux.".into())
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;

    #[test]
    fn quotes_exec_paths_with_spaces() {
        assert_eq!(
            desktop_exec_path(Path::new("/home/a b/.local/bin/lokalmusic")),
            "\"/home/a b/.local/bin/lokalmusic\""
        );
        assert_eq!(
            desktop_exec_path(Path::new("/home/user/.local/bin/lokalmusic")),
            "/home/user/.local/bin/lokalmusic"
        );
    }

    #[test]
    fn desktop_entry_has_expected_fields() {
        let entry = desktop_entry(Path::new("/home/user/.local/bin/lokalmusic"));
        assert!(entry.contains("Exec=/home/user/.local/bin/lokalmusic\n"));
        assert!(entry.contains("Icon=lokalmusic\n"));
        assert!(entry.contains("Categories=AudioVideo;Audio;Player;\n"));
    }
}

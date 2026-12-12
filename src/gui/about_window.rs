use slint::{ComponentHandle, ModelRc, VecModel};

use crate::gui::app::{self, SharedState};
use crate::gui::generated::{AboutWindow, DirEntry};
#[cfg(target_os = "macos")]
use crate::macos::macos_utils;
use crate::paths;
#[cfg(target_os = "windows")]
use crate::windows::windows_utils;

const VERSION: &str = env!("CARGO_PKG_VERSION");

// The store the app was installed from, if any
fn install_channel() -> Option<&'static str> {
    #[cfg(target_os = "macos")]
    return macos_utils::is_mac_app_store_install().then_some("Mac App Store");

    #[cfg(target_os = "windows")]
    return windows_utils::is_microsoft_store_install().then_some("Microsoft Store");

    #[cfg(not(any(target_os = "macos", target_os = "windows")))]
    return None;
}

// e.g "Version 1.0.5 (x86_64)", or "Version 1.0.5 (x86_64, Microsoft Store)" for a Store install
fn version_text() -> String {
    let arch = std::env::consts::ARCH;
    match install_channel() {
        Some(channel) => format!("Version {VERSION} ({arch}, {channel})"),
        None => format!("Version {VERSION} ({arch})"),
    }
}

// (label, path) pairs
pub fn directories() -> Vec<(String, String)> {
    // .join("") adds a trailing "/", indicating for the user that it's a directory
    let config = paths::get_config_root_dir().join("");
    let cache = paths::get_cache_root_dir().join("");
    let logs = paths::get_logs_root_dir().join("");
    let resources = paths::get_resources_basedir().join("");

    vec![
        ("Config".to_string(), config.to_string_lossy().to_string()),
        ("Cache".to_string(), cache.to_string_lossy().to_string()),
        ("Logs".to_string(), logs.to_string_lossy().to_string()),
        ("Resources".to_string(), resources.to_string_lossy().to_string()),
    ]
}

pub fn directories_entries() -> Vec<DirEntry> {
    directories()
        .into_iter()
        .map(|(label, path)| DirEntry {
            label: label.into(),
            path: path.into(),
        })
        .collect()
}

pub fn open(state: &SharedState) {
    // state.about_window gets cleared to None on actual close, so Some here only ever means
    // "currently showing"
    let already_open = state
        .borrow()
        .about_window
        .as_ref()
        .map(|w| w.clone_strong());
    if app::focus_if_open(already_open) {
        return;
    }

    let win = AboutWindow::new().expect("failed to create about window");

    // reuse the app's shared icon cache rather than a throwaway loader - it's already populated
    // for the main window's icons, and IconLoader caches by path anyway
    win.set_app_icon(
        state
            .borrow_mut()
            .icons
            .load(&paths::get_app_icon_path().to_string_lossy()),
    );
    win.set_version_text(version_text().into());
    win.set_directories(ModelRc::new(VecModel::from(directories_entries())));

    state.borrow_mut().about_window = Some(win.clone_strong());
    app::apply_theme(state);
    win.window().show().ok();

    // the main popup can show over full-screen apps, so these need to as well
    app::allow_over_fullscreen_apps(&win);

    app::clear_on_close(&win, state, |st| st.about_window = None);
}

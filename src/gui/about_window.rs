use slint::{ComponentHandle, ModelRc, VecModel};
use tracing::warn;

use crate::gui::app::{self, SharedState};
use crate::gui::generated::{AboutWindow, DirEntry, UpdateInfo, UpdateState};
use crate::update_check::UpdateStatus;
use crate::{paths, update_check};

const VERSION: &str = env!("CARGO_PKG_VERSION");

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
    win.set_version_text(format!("Version {} ({})", VERSION, std::env::consts::ARCH).into());
    win.set_directories(ModelRc::new(VecModel::from(directories_entries())));

    check_for_newer_version(&win);

    state.borrow_mut().about_window = Some(win.clone_strong());
    app::apply_theme(state);
    win.window().show().ok();

    // the main popup can show over full-screen apps, so these need to as well
    app::allow_over_fullscreen_apps(&win);

    app::clear_on_close(&win, state, |st| st.about_window = None);
}

fn check_for_newer_version(win: &AboutWindow) {
    let win = win.as_weak();
    std::thread::spawn(move || {
        let update = match update_check::check() {
            Ok(UpdateStatus::Newer(version)) => UpdateInfo {
                state: UpdateState::Newer,
                version: version.into(),
            },
            Ok(UpdateStatus::UpToDate) => UpdateInfo {
                state: UpdateState::UpToDate,
                version: Default::default(),
            },
            Ok(UpdateStatus::Skipped) => return,
            Err(e) => return warn!("Could not check for a newer version: {e}"),
        };
        // fails only if the window or the event loop is already gone
        win.upgrade_in_event_loop(move |win| win.set_update(update)).ok();
    });
}

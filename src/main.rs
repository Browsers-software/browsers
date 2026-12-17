#![windows_subsystem = "windows"]

use rolling_file;
use rolling_file::{BasicRollingFileAppender, RollingConditionBasic};
use std::str::FromStr;
use std::sync::mpsc;
use std::{env, fs, thread};
use tracing::{Level, info};
use tracing_subscriber;
use tracing_subscriber::fmt::time::OffsetTime;
use tracing_subscriber::fmt::writer::MakeWriterExt;

use browsers::gui::app;
use browsers::gui::app::UiHandle;
use browsers::utils::OSAppFinder;
use browsers::{
    MessageToMain, UrlOpenContext, UrlRouting, generate_all_browser_profiles, get_opening_rules,
    prepare_ui, print_visible_options, route_url, utils,
};
use browsers::{handle_messages_to_main, paths};

fn main() {
    // prefer Skia over Slint's default femtovg on macOS and Windows.
    // On macOS femtovg's lack of font hinting causes small-text artifacts, on Windows it needs
    // OpenGL (see Cargo.toml).
    // only kicks in if SLINT_BACKEND isn't already set, so it still doubles as an override point
    // (e.g. SLINT_BACKEND=headless for the MCP server)
    #[cfg(any(target_os = "macos", all(target_os = "windows", target_env = "msvc")))]
    if env::var_os("SLINT_BACKEND").is_none()
        && let Err(err) = slint::BackendSelector::new()
            .renderer_name("skia".to_string())
            .select()
    {
        eprintln!("Warning: failed to select the Skia renderer, using Slint's default: {err}");
    }

    // see hide_dock_icon's comment for why this is needed alongside Info.plist
    #[cfg(target_os = "macos")]
    browsers::macos::macos_native::hide_dock_icon();

    // has to run before anything else - see register_event_bridge's comment.
    // callbacks get wired up later once state exists, bridge just needs to stay alive till then
    #[cfg(target_os = "macos")]
    let bridge = browsers::macos::macos_native::register_event_bridge();

    // an update that was stopped halfway leaves a folder
    #[cfg(target_os = "macos")]
    thread::spawn(browsers::remove_update_leftovers);

    let offset_time = OffsetTime::local_rfc_3339().expect("could not get local offset!");

    let logs_root_dir = paths::get_logs_root_dir();
    fs::create_dir_all(logs_root_dir.as_path()).unwrap();

    let log_file_path = logs_root_dir.join("browsers.log");
    let file_appender = BasicRollingFileAppender::new(
        log_file_path.as_path(),
        RollingConditionBasic::new().daily(),
        3,
    )
    .unwrap();

    //let file_appender = tracing_appender::rolling::daily(logs_root_dir, "browsers.log");
    let (non_blocking, _guard) = tracing_appender::non_blocking(file_appender);

    let log_level = env::var("BROWSERS_LOG_LEVEL")
        .ok()
        .and_then(|level| Level::from_str(&level).ok())
        .unwrap_or(Level::INFO);

    if log_level == Level::DEBUG {
        // also show full backtrace if debug log level
        unsafe { env::set_var("RUST_BACKTRACE", "full") };
    }

    tracing_subscriber::fmt()
        .with_timer(offset_time)
        .with_writer(non_blocking.and(std::io::stdout))
        .with_max_level(log_level)
        .with_ansi(false)
        .init();

    info!("Starting Browsers");
    info!("Logging to {}", log_file_path.display());

    let args: Vec<String> = env::args().collect();
    //info!("{:?}", args);

    let mut url = "".to_string();
    let url_input_maybe = args
        .iter()
        .find(|i| i.starts_with("http:") || i.starts_with("https:") || i.starts_with("file:"));
    if let Some(url_input) = url_input_maybe {
        url = url_input.to_string();
    } else if let Some(file_url) = args.iter().skip(1).find_map(|i| absolute_path_to_url(i)) {
        // Windows passes a file opened via file association as a plain path, not a file:// url
        url = file_url;
    }

    let show_gui = !args.contains(&"--no-gui".to_string());
    let force_reload = args.contains(&"--reload".to_string());
    // jump straight to Settings/About, skipping the menu clicks - handy for checking UI changes
    let open_settings = args.contains(&"--settings".to_string());
    let open_about = args.contains(&"--about".to_string());

    let (main_sender, main_receiver) = mpsc::channel::<MessageToMain>();

    let app_finder = OSAppFinder::new();
    let config = app_finder.load_config();
    let mut opening_rules_and_default_profile = get_opening_rules(&config);

    let mut visible_and_hidden_profiles =
        generate_all_browser_profiles(&config, &app_finder, force_reload);

    let behavioral_settings = config.get_behavior();
    // TODO: url should not be considered here in case of macos
    //       and only the one in UrlPassedToMain should be considered
    let cleaned_url = match route_url(
        None,
        url.as_str(),
        behavioral_settings,
        &opening_rules_and_default_profile,
        &visible_and_hidden_profiles,
    ) {
        UrlRouting::OpenInProfile {
            profile,
            incognito,
            url,
        } => {
            profile.open_link(url.as_str(), incognito, None);
            // opened in a browser because of an opening rule, so we are done here
            return;
        }
        // only happens for a known source app, which a command line argument doesn't have
        UrlRouting::Quit => return,
        UrlRouting::ShowPicker { url } => url,
    };

    let url_open_context = UrlOpenContext {
        cleaned_url,
        source_app_maybe: None,
    };

    let is_default = utils::is_default_web_browser();
    let show_set_as_default = !is_default;

    let prepared_ui = prepare_ui(
        &url_open_context,
        &visible_and_hidden_profiles,
        &config,
        show_set_as_default,
    );

    if !show_gui {
        print_visible_options(&prepared_ui);
        return;
    }

    let state = app::new(
        main_sender.clone(),
        prepared_ui.url,
        prepared_ui.browsers,
        prepared_ui.hidden_browsers,
        prepared_ui.show_set_as_default,
        prepared_ui.ui_settings,
    );

    #[cfg(target_os = "macos")]
    if let Some(bridge) = &bridge {
        let resign_active_state = state.clone();
        bridge.set_resign_active_handler(move || {
            let quits = resign_active_state.borrow().quit_on_lost_focus_applies();
            if quits {
                std::process::exit(browsers::QUIT_EXIT_CODE);
            }
        });

        let open_urls_sender = main_sender.clone();
        bridge.set_open_urls_handler(move |sender_bundle_id, url| {
            let _ = open_urls_sender.send(MessageToMain::UrlPassedToMain(
                sender_bundle_id.unwrap_or_default(),
                url,
            ));
        });
    }

    let ui_handle = UiHandle::new(&state);
    let behavioral_config = behavioral_settings.clone();
    thread::spawn(move || {
        handle_messages_to_main(
            main_receiver,
            ui_handle,
            &mut opening_rules_and_default_profile,
            &mut visible_and_hidden_profiles,
            &app_finder,
            behavioral_config,
        );
    });

    if open_settings {
        browsers::gui::settings_window::open(&state);
    }
    if open_about {
        browsers::gui::about_window::open(&state);
    }

    app::run(&state);
}

// a command line argument that is an absolute file path, as a file:// url
fn absolute_path_to_url(arg: &str) -> Option<String> {
    url::Url::from_file_path(arg).ok().map(|u| u.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn absolute_path_becomes_file_url() {
        let path = env::temp_dir().join("browsers test page.html");

        let url = absolute_path_to_url(path.to_str().unwrap()).unwrap();
        assert!(url.starts_with("file:///"), "{url}");
        assert!(url.ends_with("/browsers%20test%20page.html"), "{url}");
    }

    #[test]
    fn flags_and_relative_paths_are_not_urls() {
        assert_eq!(absolute_path_to_url("--no-gui"), None);
        assert_eq!(absolute_path_to_url("page.html"), None);
    }
}

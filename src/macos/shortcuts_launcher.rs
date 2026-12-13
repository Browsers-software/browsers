// When this app is running under the App Sandbox, spawning `open -b <id> --args ...` ourselves
// loses the arguments: macOS drops them for any app-launch a sandboxed process initiates
// (confirmed by testing, see NOTES-macos-access.md - not in this repo, a working file kept
// outside version control). Routing the same launch through a user-installed Shortcuts
// automation does get the arguments through, because the shell script inside it runs as
// Shortcuts' own process, not as a child of ours, so it isn't bound by our sandbox.
//
// This module builds the command to trigger that shortcut, and imports it from the bundled,
// hand-built, pre-signed asset at resources/shortcuts/BrowsersLauncher.shortcut (the same way
// the repository.toml and app icon are static assets, not something generated at runtime - see
// paths::get_resources_basedir(), which also makes this testable from a debug build, unlike going
// through macos_utils::get_this_app_resources_dir() directly) by opening that file directly, same
// as double-clicking it in Finder - it does not create or sign the shortcut file itself, which
// cannot be done outside the Shortcuts app (see NOTES-macos-access.md, kept outside version
// control).
use std::process::Command;

use tracing::{debug, warn};

use crate::paths;

// Name of the shortcut this app expects to already be imported into the user's Shortcuts
// library (via start_import(), triggered from a one-time Settings action).
pub const SHORTCUT_NAME: &str = "BrowsersLauncher";

// Separates the fields of the payload passed as the shortcut's single text input (the bundle id,
// then each argument). The Unicode "unit separator" control character is vanishingly unlikely to
// appear in a bundle id or a CLI argument, unlike a space or any other printable character.
const FIELD_SEPARATOR: char = '\u{1f}';

// NOT YET VERIFIED END TO END: whether percent-encoding a value containing FIELD_SEPARATOR (or
// a space, as in a real Chrome profile directory name) actually arrives intact as the shortcut's
// $1 - only a plain URL with no unusual characters has been tested so far. See
// NOTES-macos-access.md, "payload encoding", before relying on this in a release.
fn percent_encode(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.as_bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(*byte as char);
            }
            _ => {
                out.push('%');
                out.push_str(&format!("{:02X}", byte));
            }
        }
    }
    out
}

// Builds the `shortcuts://run-shortcut` URL that asks the already-imported shortcut to launch
// `bundle_id` with `args` as its command-line arguments (the corresponding Run Shell Script
// action is expected to split the payload on FIELD_SEPARATOR and run
// `open -n -b "$bundle_id" --args "${args[@]}"`).
fn build_run_shortcut_url(bundle_id: &str, args: &[String]) -> String {
    let mut payload = bundle_id.to_string();
    for arg in args {
        payload.push(FIELD_SEPARATOR);
        payload.push_str(arg);
    }

    format!(
        "shortcuts://run-shortcut?name={}&input=text&text={}",
        percent_encode(SHORTCUT_NAME),
        percent_encode(&payload)
    )
}

// The Command to spawn in place of a direct `open -b <id> --args ...` call, when this process is
// sandboxed (see macos_utils::is_sandboxed()). Spawning `open` with a `shortcuts://` URL is an
// ordinary, unprivileged "open this URL" request - the same mechanism used to open any other URL
// - so it is not subject to the argument-dropping behaviour that applies specifically to
// `open -b <id> --args ...` launches of another app bundle.
pub fn build_run_shortcut_command(bundle_id: &str, args: &[String]) -> Command {
    let url = build_run_shortcut_url(bundle_id, args);
    let mut cmd = Command::new("open");
    cmd.arg(&url);
    debug!("Launching via Shortcuts ({}): {:?}", SHORTCUT_NAME, cmd);
    cmd
}

// Whether SHORTCUT_NAME is already in the user's Shortcuts library. Spawns `shortcuts list` as
// an ordinary child process (not via `open -b`), which should be unaffected by our own sandbox -
// unlike build_run_shortcut_command() above, this specific call has not been tested from a
// sandboxed build yet (see NOTES-macos-access.md, "Option B").
pub fn is_shortcut_imported() -> bool {
    let output = match Command::new("/usr/bin/shortcuts").arg("list").output() {
        Ok(output) => output,
        Err(err) => {
            debug!("Could not run `shortcuts list`: {}", err);
            return false;
        }
    };
    String::from_utf8_lossy(&output.stdout)
        .lines()
        .any(|line| line.trim() == SHORTCUT_NAME)
}

// Path of the bundled .shortcut file - see build-mac.sh, and resources/shortcuts/ for the debug
// build's copy of the same file.
fn bundled_shortcut_path() -> std::path::PathBuf {
    paths::get_resources_basedir()
        .join("shortcuts")
        .join("BrowsersLauncher.shortcut")
}

// Starts importing the bundled shortcut into the user's Shortcuts library, by opening the .shortcut
// file directly (same as double-clicking it in Finder) - `shortcuts://import-shortcut`'s `url=`
// only accepts a remote (e.g. iCloud-hosted) URL, not a local file:// path, confirmed by testing
// (see NOTES-macos-access.md). Fire-and-forget: this only reports whether the open request was
// sent, not whether the user went on to tap "Add Shortcut" in the confirmation screen it opens -
// that confirmation can't be skipped. Call is_shortcut_imported() afterwards, e.g. when Settings
// regains focus, to find out whether it actually went through.
pub fn start_import() -> bool {
    let shortcut_path = bundled_shortcut_path();
    if !shortcut_path.exists() {
        warn!(
            "Bundled shortcut not found at {}, not importing",
            shortcut_path.display()
        );
        return false;
    }
    match Command::new("open").arg(&shortcut_path).status() {
        Ok(status) if status.success() => true,
        Ok(status) => {
            warn!("`open` for the Shortcuts import exited with {}", status);
            false
        }
        Err(err) => {
            warn!("Could not start the Shortcuts import: {}", err);
            false
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn run_shortcut_url_has_no_raw_separator_or_space() {
        let url = build_run_shortcut_url(
            "com.google.Chrome",
            &["--profile-directory=Profile 1".to_string()],
        );
        assert!(!url.contains(' '));
        assert!(!url.contains(FIELD_SEPARATOR));
        assert!(url.starts_with("shortcuts://run-shortcut?name=BrowsersLauncher&input=text&text="));
    }
}

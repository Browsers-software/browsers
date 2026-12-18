//! Puts the downloaded app in place of the running one.
//! The archive is first extracted in the folder of updates, and checked there.
//! The two apps are swapped right away. The old app is then removed.
//! The running process keeps using the files it has open, and the new app is used from the next start.
//! The swap is one rename, which works only inside a volume, so both apps must be on the same one.

use std::error::Error;
use std::ffi::CString;
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::{Duration, SystemTime};

// The extracted folders of an update are called this, with the process id after it.
const STAGING_PREFIX: &str = "staging-";
// the app in the archive
const ARCHIVE_APP: &str = "Browsers.app";

// how long a folder of an update may stay, which is more than any download or install takes
const LEFTOVER_AGE: Duration = Duration::from_secs(60 * 60);

pub(crate) struct StagedUpdate {
    // the new app, in a folder of the update
    new_app: PathBuf,
    current_app: PathBuf,
}

/// The app that is running, or None when it is not run from an app, like `cargo run`.
pub(crate) fn current_app() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?.canonicalize().ok()?;
    // Browsers.app/Contents/MacOS/browsers
    let app = exe.ancestors().nth(3)?;
    (app.extension()? == "app").then(|| app.to_path_buf())
}

/// Whether this user can replace the app with one that is extracted in `updates_dir`.
/// The folder of the app must be writable, and so must the app itself, as the swap changes both.
/// That is not so in /Applications for a standard user, or for an app that another user installed.
/// The app must also be on the same volume as `updates_dir`, which an app on an external drive is not.
pub(crate) fn can_replace(app: &Path, updates_dir: &Path) -> bool {
    app.parent().is_some_and(is_writable) && is_writable(app) && same_volume(updates_dir, app)
}

// The folder may not exist yet, and then its nearest folder that does decides.
fn same_volume(path: &Path, other: &Path) -> bool {
    let volume = |path: &Path| {
        path.ancestors()
            .find_map(|path| std::fs::metadata(path).ok())
            .map(|metadata| metadata.dev())
    };
    matches!((volume(path), volume(other)), (Some(a), Some(b)) if a == b)
}

fn is_writable(path: &Path) -> bool {
    let Ok(path) = CString::new(path.as_os_str().as_bytes()) else {
        return false;
    };
    // SAFETY: path is a valid C string, and access only reads it
    unsafe { libc::access(path.as_ptr(), libc::W_OK) == 0 }
}

/// Extracts the archive in `updates_dir` and checks what came out.
/// It is the app of `version`, with the same bundle identifier as `current_app`, and a valid signature.
/// The signature check is a sanity check, like for a damaged download, and not what the trust is based on.
pub(crate) fn stage(
    archive: &Path,
    version: &str,
    current_app: &Path,
    updates_dir: &Path,
) -> Result<StagedUpdate, Box<dyn Error>> {
    if !same_volume(updates_dir, current_app) {
        return Err("the app is not on the volume of the updates".into());
    }
    remove_leftovers(updates_dir);

    let staging = updates_dir.join(format!("{STAGING_PREFIX}{}", std::process::id()));
    // a try that did not finish
    let _ = std::fs::remove_dir_all(&staging);
    std::fs::create_dir_all(&staging)?;

    let result = extract_and_check(archive, version, current_app, &staging);
    if result.is_err() {
        let _ = std::fs::remove_dir_all(&staging);
    }
    result
}

fn extract_and_check(
    archive: &Path,
    version: &str,
    current_app: &Path,
    staging: &Path,
) -> Result<StagedUpdate, Box<dyn Error>> {
    run(Command::new("/usr/bin/tar")
        .arg("-xzf")
        .arg(archive)
        .arg("-C")
        .arg(staging))?;

    let new_app = staging.join(ARCHIVE_APP);
    // a link there would make the checks look at one place, and the swap move another
    if !std::fs::symlink_metadata(&new_app)?.is_dir() {
        return Err(format!("the archive has no {ARCHIVE_APP}").into());
    }

    let found = plist_value(&new_app, "CFBundleShortVersionString")?;
    if found != version {
        return Err(format!("the archive has version {found}, not {version}").into());
    }
    let found = plist_value(&new_app, "CFBundleIdentifier")?;
    let expected = plist_value(current_app, "CFBundleIdentifier")?;
    if found != expected {
        return Err(format!("the archive has app {found}, not {expected}").into());
    }

    run(Command::new("/usr/bin/codesign")
        .args(["--verify", "--deep", "--strict"])
        .arg(&new_app))?;

    Ok(StagedUpdate {
        new_app,
        current_app: current_app.to_path_buf(),
    })
}

/// Swaps the new app and the current one in one step, so that there is always an app at that path.
/// The old app is then at the place of the new one, and is removed with its folder.
/// If the swap fails nothing has changed, and the extracted app is removed.
pub(crate) fn install(update: &StagedUpdate) -> Result<(), Box<dyn Error>> {
    let new = CString::new(update.new_app.as_os_str().as_bytes())?;
    let current = CString::new(update.current_app.as_os_str().as_bytes())?;
    // SAFETY: both are valid C strings, and renamex_np only reads them
    let result = unsafe { libc::renamex_np(new.as_ptr(), current.as_ptr(), libc::RENAME_SWAP) };
    let error = (result != 0).then(std::io::Error::last_os_error);
    // after a swap this holds the old app. A failure to remove it only leaves a folder, which a later launch removes
    if let Some(staging) = update.new_app.parent() {
        let _ = std::fs::remove_dir_all(staging);
    }
    error.map_or(Ok(()), |error| Err(error.into()))
}

/// Removes what updates that did not finish left in `updates_dir`, like when the app was stopped.
/// What an update that is going on now has made is too new to be removed.
pub(crate) fn remove_leftovers(updates_dir: &Path) {
    let Ok(entries) = std::fs::read_dir(updates_dir) else {
        return;
    };
    for entry in entries.flatten() {
        let age = entry
            .metadata()
            .and_then(|metadata| metadata.modified())
            .ok()
            .and_then(|modified| SystemTime::now().duration_since(modified).ok());
        if age.is_some_and(|age| age > LEFTOVER_AGE) {
            let path = entry.path();
            let _ = std::fs::remove_dir_all(&path).or_else(|_| std::fs::remove_file(&path));
        }
    }
}

fn plist_value(app: &Path, key: &str) -> Result<String, Box<dyn Error>> {
    let output = Command::new("/usr/bin/plutil")
        .args(["-extract", key, "raw", "-o", "-"])
        .arg(app.join("Contents/Info.plist"))
        .output()?;
    if !output.status.success() {
        return Err(format!("{key} is not in the Info.plist of the app").into());
    }
    Ok(String::from_utf8(output.stdout)?.trim().to_string())
}

fn run(command: &mut Command) -> Result<(), Box<dyn Error>> {
    let output = command.output()?;
    if !output.status.success() {
        return Err(format!(
            "{:?} failed: {}",
            command.get_program(),
            String::from_utf8_lossy(&output.stderr).trim()
        )
        .into());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    // An app that has a valid signature, which is not that of the developer.
    fn make_app(path: &Path, identifier: &str, version: &str) {
        std::fs::create_dir_all(path.join("Contents/MacOS")).unwrap();
        std::fs::write(
            path.join("Contents/Info.plist"),
            format!(
                r#"<?xml version="1.0" encoding="UTF-8"?>
<plist version="1.0"><dict>
<key>CFBundleIdentifier</key><string>{identifier}</string>
<key>CFBundleShortVersionString</key><string>{version}</string>
<key>CFBundleExecutable</key><string>app</string>
<key>CFBundlePackageType</key><string>APPL</string>
</dict></plist>"#
            ),
        )
        .unwrap();
        std::fs::copy("/usr/bin/true", path.join("Contents/MacOS/app")).unwrap();
        std::fs::write(path.join("Contents/Resources.txt"), version).unwrap();
        run(Command::new("/usr/bin/codesign")
            .args(["--force", "--deep", "--sign", "-"])
            .arg(path))
        .unwrap();
    }

    // the archive of a release, which has ./Browsers.app in it
    fn make_archive(dir: &Path, identifier: &str, version: &str) -> PathBuf {
        let source = dir.join(format!("source-{version}"));
        make_app(&source.join(ARCHIVE_APP), identifier, version);
        let archive = dir.join(format!("{version}.tar.gz"));
        run(Command::new("/usr/bin/tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&source)
            .arg(format!("./{ARCHIVE_APP}")))
        .unwrap();
        archive
    }

    struct Setup {
        dir: tempfile::TempDir,
        // the app which is running
        current: PathBuf,
        // where updates are extracted, which is not made until the first update
        updates: PathBuf,
    }

    fn setup() -> Setup {
        let dir = tempfile::tempdir().unwrap();
        let current = dir.path().join("apps/Browsers.app");
        make_app(&current, "software.Browsers", "1.0.9");
        let updates = dir.path().join("updates");
        Setup {
            dir,
            current,
            updates,
        }
    }

    fn version_of(app: &Path) -> String {
        plist_value(app, "CFBundleShortVersionString").unwrap()
    }

    impl Setup {
        fn stage(&self, archive: &Path, version: &str) -> Result<StagedUpdate, Box<dyn Error>> {
            stage(archive, version, &self.current, &self.updates)
        }

        // what is in the folder of updates, which is nothing after an update that failed or finished
        fn staging_folders(&self) -> usize {
            std::fs::read_dir(&self.updates)
                .map(|entries| entries.count())
                .unwrap_or(0)
        }
    }

    #[test]
    fn the_new_app_replaces_the_current_one_and_the_old_one_is_removed() {
        let setup = setup();
        let archive = make_archive(setup.dir.path(), "software.Browsers", "1.0.10");

        let update = setup.stage(&archive, "1.0.10").unwrap();
        // staged, and nothing is replaced yet
        assert_eq!(version_of(&setup.current), "1.0.9");
        assert_eq!(version_of(&update.new_app), "1.0.10");

        install(&update).unwrap();
        assert_eq!(version_of(&setup.current), "1.0.10");
        // the old app is gone, with the folder of the update
        assert!(!update.new_app.exists());
        assert_eq!(setup.staging_folders(), 0);
        // and the new app at its new place is still a whole, signed app
        run(Command::new("/usr/bin/codesign")
            .args(["--verify", "--deep", "--strict"])
            .arg(&setup.current))
        .unwrap();
    }

    #[test]
    fn a_swap_that_fails_leaves_nothing_behind() {
        let setup = setup();
        let archive = make_archive(setup.dir.path(), "software.Browsers", "1.0.10");
        let update = setup.stage(&archive, "1.0.10").unwrap();
        // the app is gone, so there is nothing to swap with
        std::fs::remove_dir_all(&setup.current).unwrap();

        assert!(install(&update).is_err());
        assert_eq!(setup.staging_folders(), 0);
        assert!(!setup.current.exists());
    }

    #[test]
    fn refuses_an_archive_of_another_version() {
        let setup = setup();
        let archive = make_archive(setup.dir.path(), "software.Browsers", "1.0.10");

        assert!(setup.stage(&archive, "1.0.11").is_err());
        assert_eq!(setup.staging_folders(), 0);
        assert_eq!(version_of(&setup.current), "1.0.9");
    }

    #[test]
    fn refuses_another_app() {
        let setup = setup();
        let archive = make_archive(setup.dir.path(), "com.example.Other", "1.0.10");

        assert!(setup.stage(&archive, "1.0.10").is_err());
        assert_eq!(setup.staging_folders(), 0);
    }

    #[test]
    fn refuses_an_app_that_was_changed_after_it_was_signed() {
        let setup = setup();
        let source = setup.dir.path().join("changed");
        make_app(&source.join(ARCHIVE_APP), "software.Browsers", "1.0.10");
        std::fs::write(
            source.join(ARCHIVE_APP).join("Contents/Resources.txt"),
            "changed",
        )
        .unwrap();
        let archive = setup.dir.path().join("changed.tar.gz");
        run(Command::new("/usr/bin/tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&source)
            .arg(format!("./{ARCHIVE_APP}")))
        .unwrap();

        assert!(setup.stage(&archive, "1.0.10").is_err());
        assert_eq!(setup.staging_folders(), 0);
    }

    #[test]
    fn refuses_an_archive_that_is_not_one() {
        let setup = setup();
        let archive = setup.dir.path().join("not-an-archive.tar.gz");
        std::fs::write(&archive, "this is not a tar file").unwrap();

        assert!(setup.stage(&archive, "1.0.10").is_err());
        assert_eq!(setup.staging_folders(), 0);
    }

    #[test]
    fn refuses_an_archive_without_the_app() {
        let setup = setup();
        let source = setup.dir.path().join("other");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("file.txt"), "text").unwrap();
        let archive = setup.dir.path().join("other.tar.gz");
        run(Command::new("/usr/bin/tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&source)
            .arg("file.txt"))
        .unwrap();

        assert!(setup.stage(&archive, "1.0.10").is_err());
        assert_eq!(setup.staging_folders(), 0);
    }

    #[test]
    fn refuses_a_link_in_place_of_the_app() {
        let setup = setup();
        let source = setup.dir.path().join("linked");
        std::fs::create_dir_all(&source).unwrap();
        std::os::unix::fs::symlink(&setup.current, source.join(ARCHIVE_APP)).unwrap();
        let archive = setup.dir.path().join("linked.tar.gz");
        run(Command::new("/usr/bin/tar")
            .arg("-czf")
            .arg(&archive)
            .arg("-C")
            .arg(&source)
            .arg(format!("./{ARCHIVE_APP}")))
        .unwrap();

        assert!(setup.stage(&archive, "1.0.9").is_err());
        assert_eq!(setup.staging_folders(), 0);
    }

    #[test]
    fn what_old_updates_left_is_removed_and_what_is_new_is_not() {
        let setup = setup();
        let updates = &setup.updates;
        std::fs::create_dir(updates).unwrap();
        let old = updates.join(format!("{STAGING_PREFIX}1"));
        let old_file = updates.join("browsers_mac_1.0.9.tar.gz.part");
        let new = updates.join(format!("{STAGING_PREFIX}2"));
        std::fs::create_dir(&old).unwrap();
        std::fs::write(&old_file, "half").unwrap();
        std::fs::create_dir(&new).unwrap();
        let two_hours_ago = SystemTime::now() - Duration::from_secs(2 * 60 * 60);
        for path in [&old, &old_file] {
            std::fs::File::open(path)
                .unwrap()
                .set_modified(two_hours_ago)
                .unwrap();
        }

        remove_leftovers(updates);

        assert!(!old.exists());
        assert!(!old_file.exists());
        assert!(new.exists());
        // and the app is not in there
        assert!(setup.current.exists());
    }

    #[test]
    fn refuses_an_app_on_another_volume() {
        let setup = setup();
        let archive = make_archive(setup.dir.path(), "software.Browsers", "1.0.10");
        // /dev is its own volume
        let elsewhere = Path::new("/dev/updates");

        assert!(!same_volume(elsewhere, &setup.current));
        assert!(!can_replace(&setup.current, elsewhere));
        // it is the volume that is refused, and not that /dev cannot be written to
        let error = stage(&archive, "1.0.10", &setup.current, elsewhere)
            .err()
            .unwrap()
            .to_string();
        assert!(error.contains("volume"), "{error}");
        assert!(!elsewhere.exists());
        // while a folder that is not made yet counts as where it will be made
        assert!(same_volume(&setup.updates, &setup.current));
        assert!(!setup.updates.exists());
    }

    fn set_mode(path: &Path, mode: u32) {
        let mut permissions = std::fs::metadata(path).unwrap().permissions();
        std::os::unix::fs::PermissionsExt::set_mode(&mut permissions, mode);
        std::fs::set_permissions(path, permissions).unwrap();
    }

    #[test]
    fn an_app_or_folder_that_cannot_be_written_to_cannot_be_updated() {
        let setup = setup();
        assert!(can_replace(&setup.current, &setup.updates));

        let parent = setup.current.parent().unwrap();
        set_mode(parent, 0o555);
        assert!(!can_replace(&setup.current, &setup.updates));
        set_mode(parent, 0o755);

        // for example an app that another user installed
        set_mode(&setup.current, 0o555);
        assert!(!can_replace(&setup.current, &setup.updates));
        set_mode(&setup.current, 0o755);
        assert!(can_replace(&setup.current, &setup.updates));
    }

    #[test]
    fn the_app_that_is_running_is_known_only_inside_an_app() {
        // the tests run from target/, which is not an app
        assert_eq!(current_app(), None);
    }
}

//! Asks a TUF repository whether a newer version of the app has been released.
//! Nothing is downloaded or installed, apart from the signed metadata.

use std::collections::HashMap;
use std::error::Error;
use std::path::Path;

use serde::Deserialize;
use tough::{HttpTransport, IntoVec, Repository, RepositoryLoader, TargetName, Transport};
use url::Url;

#[cfg(target_os = "macos")]
use objc2_foundation::NSProcessInfo;

use crate::paths;
#[cfg(target_os = "windows")]
use crate::windows::windows_utils;

// The trusted root metadata of the TUF repository.
// The check is disabled while this file is empty.
pub(crate) const TRUSTED_ROOT: &[u8] = include_bytes!("../resources/tuf/root.json");

// published by .github/workflows/update-metadata.yml
pub(crate) const REPOSITORY_URL: &str = "https://updates.browsers.software/";

// published by tools/tuf_publish.sh
const RELEASES_TARGET: &str = "releases.json";

// the name of the list of this platform in releases.json
#[cfg(target_os = "macos")]
const PLATFORM: &str = "macos";
#[cfg(target_os = "windows")]
const PLATFORM: &str = "windows";
#[cfg(not(any(target_os = "macos", target_os = "windows")))]
const PLATFORM: &str = "linux";

#[derive(Deserialize, Debug, PartialEq)]
struct Release {
    version: String,
    // the oldest system that the release runs on, if there is a limit
    min_os: Option<String>,
    // where to download the archive from, which the first releases did not say
    url: Option<String>,
}

/// False when this build never checks, so there is nothing to offer in the UI.
pub fn is_available() -> bool {
    if TRUSTED_ROOT.is_empty() {
        return false;
    }

    // the Store updates the app itself, and a Store install must not make requests for this
    #[cfg(target_os = "windows")]
    if windows_utils::is_microsoft_store_install() {
        return false;
    }

    true
}

pub enum UpdateStatus {
    /// No check was made, as it is disabled for this build.
    Skipped,
    UpToDate,
    /// The released version, which is newer than the running one.
    Newer(String),
}

/// Compares the newest release which this system can run to the running version.
/// That can be older than the newest release, which a newer system may run.
/// Blocks on network requests, so call it off the UI thread.
pub fn check() -> Result<UpdateStatus, Box<dyn Error>> {
    if !is_available() {
        return Ok(UpdateStatus::Skipped);
    }

    // TUF remembers the metadata it has seen here, to detect rollback attacks
    let datastore = paths::get_cache_root_dir().join("tuf");
    std::fs::create_dir_all(&datastore)?;

    let release = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(async {
            let repository = load_repository(
                TRUSTED_ROOT,
                Url::parse(REPOSITORY_URL)?,
                HttpTransport::default(),
                &datastore,
            )
            .await?;
            newest_release(&repository, PLATFORM, running_os()).await
        })?;

    Ok(release
        .and_then(|release| newer_than(&release.version, env!("CARGO_PKG_VERSION")))
        .map_or(UpdateStatus::UpToDate, UpdateStatus::Newer))
}

/// The version of the running system, for the platforms whose releases have a minimum.
#[cfg(target_os = "macos")]
fn running_os() -> Option<[u64; 3]> {
    let version = NSProcessInfo::processInfo().operatingSystemVersion();
    Some([
        version.majorVersion as u64,
        version.minorVersion as u64,
        version.patchVersion as u64,
    ])
}

#[cfg(not(target_os = "macos"))]
fn running_os() -> Option<[u64; 3]> {
    None
}

async fn load_repository(
    root: &[u8],
    repository_url: Url,
    transport: impl Transport + 'static,
    datastore: &Path,
) -> Result<Repository, Box<dyn Error>> {
    Ok(RepositoryLoader::new(
        &root,
        repository_url.join("metadata/")?,
        repository_url.join("targets/")?,
    )
    .transport(transport)
    .datastore(datastore)
    .load()
    .await?)
}

/// The newest release in the list of `platform` that `os` can run, if there is one.
/// The lists of the other platforms are not read.
async fn newest_release(
    repository: &Repository,
    platform: &str,
    os: Option<[u64; 3]>,
) -> Result<Option<Release>, Box<dyn Error>> {
    let bytes = repository
        .read_target(&TargetName::new(RELEASES_TARGET)?)
        .await?
        .ok_or("repository has no releases")?
        .into_vec()
        .await?;

    // a file in the first format has no list for the platform, and is an error here
    let mut lists = serde_json::from_slice::<HashMap<String, serde_json::Value>>(&bytes)?;
    let list = lists
        .remove(platform)
        .ok_or_else(|| format!("repository has no releases for {platform}"))?;
    Ok(newest_compatible(serde_json::from_value(list)?, os))
}

/// The newest release that `os` can run, which is every release when `os` is not known.
/// A release without a minimum runs on any system.
/// A release that does not say where its archive is, like the first ones, is not offered.
fn newest_compatible(releases: Vec<Release>, os: Option<[u64; 3]>) -> Option<Release> {
    releases
        .into_iter()
        .filter(|release| release.url.is_some())
        .filter_map(|release| {
            let version = parse_numbers(&release.version)?;
            let min_os = release.min_os.as_deref().map(parse_numbers);
            Some((version, min_os, release))
        })
        .filter(|(_, min_os, _)| match min_os {
            None => true,
            // a minimum that can not be read is not guessed at
            Some(None) => false,
            Some(Some(min_os)) => os.is_none_or(|os| *min_os <= os),
        })
        .max_by_key(|(version, _, _)| *version)
        .map(|(_, _, release)| release)
}

// "1.2.3", where fewer parts count as 0, so "10.12" is 10.12.0
fn parse_numbers(text: &str) -> Option<[u64; 3]> {
    let parts = text
        .split('.')
        .map(|part| part.parse().ok())
        .collect::<Option<Vec<u64>>>()?;
    if parts.len() > 3 {
        return None;
    }
    let mut numbers = [0; 3];
    numbers[..parts.len()].copy_from_slice(&parts);
    Some(numbers)
}

// None if `latest` is not newer, or either version is not in the "1.2.3" form
pub(crate) fn newer_than(latest: &str, current: &str) -> Option<String> {
    fn parse(version: &str) -> Option<Vec<u64>> {
        let parts = version
            .split('.')
            .map(|part| part.parse().ok())
            .collect::<Option<Vec<u64>>>()?;
        (parts.len() == 3).then_some(parts)
    }

    (parse(latest)? > parse(current)?).then(|| latest.to_string())
}

#[cfg(test)]
pub(crate) mod test_support;

#[cfg(test)]
mod tests {
    use tough::FilesystemTransport;

    use super::*;
    use test_support::create_repository;

    fn release(version: &str, min_os: Option<&str>) -> Release {
        Release {
            version: version.to_string(),
            min_os: min_os.map(str::to_string),
            url: Some(format!(
                "https://github.com/Browsers-software/b/{version}/a.tar.gz"
            )),
        }
    }

    fn newest(releases: Vec<Release>, os: Option<[u64; 3]>) -> Option<String> {
        newest_compatible(releases, os).map(|release| release.version)
    }

    #[test]
    fn the_newest_release_that_the_os_can_run_is_chosen() {
        let releases = || {
            vec![
                release("1.0.9", Some("10.12.0")),
                release("1.0.10", Some("11.0.0")),
                release("1.0.8", Some("10.12.0")),
            ]
        };

        assert_eq!(newest(releases(), Some([14, 2, 1])), Some("1.0.10".to_string()));
        assert_eq!(newest(releases(), Some([11, 0, 0])), Some("1.0.10".to_string()));
        assert_eq!(newest(releases(), Some([10, 15, 7])), Some("1.0.9".to_string()));
        assert_eq!(newest(releases(), Some([10, 12, 0])), Some("1.0.9".to_string()));
        assert_eq!(newest(releases(), Some([10, 11, 6])), None);
    }

    #[test]
    fn a_platform_that_does_not_know_its_system_gets_every_release() {
        let releases = vec![release("1.0.9", Some("10.12.0")), release("1.0.10", Some("99.0.0"))];

        assert_eq!(newest(releases, None), Some("1.0.10".to_string()));
    }

    #[test]
    fn a_release_without_a_minimum_runs_on_any_system() {
        let releases = vec![release("1.0.9", Some("10.12.0")), release("1.0.10", None)];

        assert_eq!(newest(releases, Some([10, 12, 0])), Some("1.0.10".to_string()));
    }

    #[test]
    fn a_minimum_that_can_not_be_read_is_not_offered() {
        let releases = || vec![release("1.0.9", Some("10.12.0")), release("1.0.10", Some("later"))];

        assert_eq!(newest(releases(), Some([14, 0, 0])), Some("1.0.9".to_string()));
        assert_eq!(newest(releases(), None), Some("1.0.9".to_string()));
    }

    #[test]
    fn versions_are_compared_by_number() {
        // 1.0.10 is newer than 1.0.9, and "10.12" means 10.12.0
        let releases = vec![release("1.0.9", Some("10.12")), release("1.0.10", Some("10.12.0"))];
        assert_eq!(newest(releases, Some([10, 12, 0])), Some("1.0.10".to_string()));
        assert_eq!(parse_numbers("1.0.10.1"), None);
        assert_eq!(parse_numbers("1.x"), None);
    }

    #[test]
    fn a_release_without_an_address_is_not_offered() {
        let mut newest_release = release("1.0.10", Some("10.12.0"));
        newest_release.url = None;
        let releases = vec![release("1.0.9", Some("10.12.0")), newest_release];

        assert_eq!(newest(releases, Some([14, 0, 0])), Some("1.0.9".to_string()));
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn reads_the_running_macos() {
        // A binary built for an old macOS would be told it runs on 10.16 on Big Sur and later.
        let [major, minor, _] = running_os().unwrap();
        println!("macOS {major}.{minor}");
        assert!(major >= 11 || (major == 10 && minor >= 12), "{major}.{minor}");
        assert_eq!(
            std::process::Command::new("sw_vers")
                .arg("-productVersion")
                .output()
                .map(|output| {
                    String::from_utf8_lossy(&output.stdout)
                        .trim()
                        .split('.')
                        .next()
                        .unwrap()
                        .parse::<u64>()
                        .unwrap()
                })
                .unwrap(),
            major
        );
    }

    // the newest release in the list of `platform` of a repository that holds `targets`
    fn newest_in_repository(
        targets: &[(&str, &[u8])],
        platform: &str,
        os: Option<[u64; 3]>,
    ) -> Result<Option<String>, Box<dyn Error>> {
        let dir = tempfile::tempdir().unwrap();
        let root = create_repository(dir.path(), targets);
        newest_in(dir.path(), &root, platform, os)
    }

    fn newest_in(
        dir: &Path,
        root: &[u8],
        platform: &str,
        os: Option<[u64; 3]>,
    ) -> Result<Option<String>, Box<dyn Error>> {
        let datastore = tempfile::tempdir().unwrap();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(async {
                let repository = load_repository(
                    root,
                    Url::from_directory_path(dir.join("repository")).unwrap(),
                    FilesystemTransport,
                    datastore.path(),
                )
                .await?;
                Ok(newest_release(&repository, platform, os)
                    .await?
                    .map(|release| release.version))
            })
    }

    const LISTS: &str = r#"{
        "macos": [
            {"version":"1.0.10","archive":"a","min_os":"11.0.0","url":"https://example.com/a","release_notes":"https://example.com/n"},
            {"version":"1.0.9","archive":"b","min_os":"10.12.0","url":"https://example.com/b"}
        ],
        "windows": [{"version":"1.0.11","archive":"w","url":"https://example.com/w"}],
        "linux": [{"version":"1.0.12","archive":"l","url":"https://example.com/l"}, 7]
    }"#;

    #[test]
    fn reads_the_list_of_the_platform_and_nothing_else() {
        let targets: &[(&str, &[u8])] = &[(RELEASES_TARGET, LISTS.as_bytes())];

        assert_eq!(
            newest_in_repository(targets, "macos", Some([14, 0, 0])).unwrap(),
            Some("1.0.10".to_string())
        );
        assert_eq!(
            newest_in_repository(targets, "macos", Some([10, 15, 0])).unwrap(),
            Some("1.0.9".to_string())
        );
        assert_eq!(newest_in_repository(targets, "macos", Some([10, 11, 0])).unwrap(), None);
        assert_eq!(
            newest_in_repository(targets, "windows", None).unwrap(),
            Some("1.0.11".to_string())
        );
        // the list of Linux has an item which is not a release, and only Linux fails on it
        assert!(newest_in_repository(targets, "linux", None).is_err());
    }

    #[test]
    fn a_platform_without_a_list_is_an_error() {
        let list = br#"{"windows":[{"version":"1.0.11","url":"https://example.com/w"}]}"#;

        assert!(newest_in_repository(&[(RELEASES_TARGET, list)], "macos", None).is_err());
    }

    #[test]
    fn a_file_in_the_first_format_is_an_error() {
        // it had one list, with the platform inside each release
        let list = br#"{"releases":[{"version":"1.0.9","macos":{"archive":"a","min_os":"10.12.0","url":"https://example.com/a"}}]}"#;

        assert!(newest_in_repository(&[(RELEASES_TARGET, list)], "macos", None).is_err());
    }

    #[test]
    fn a_repository_without_releases_is_an_error() {
        let targets: &[(&str, &[u8])] = &[("latest-version.json", br#"{"version":"1.0.9"}"#)];

        assert!(newest_in_repository(targets, "macos", None).is_err());
    }

    #[test]
    fn rejects_repository_signed_with_other_keys() {
        let dir = tempfile::tempdir().unwrap();
        create_repository(dir.path(), &[(RELEASES_TARGET, LISTS.as_bytes())]);
        let other_dir = tempfile::tempdir().unwrap();
        let other_root = create_repository(other_dir.path(), &[(RELEASES_TARGET, LISTS.as_bytes())]);

        assert!(newest_in(dir.path(), &other_root, "macos", None).is_err());
    }

    #[test]
    fn rejects_tampered_releases_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = create_repository(dir.path(), &[(RELEASES_TARGET, LISTS.as_bytes())]);
        for entry in std::fs::read_dir(dir.path().join("repository/targets")).unwrap() {
            let path = entry.unwrap().path();
            if path.to_string_lossy().ends_with(RELEASES_TARGET) {
                // copy_target may have linked or copied the source file, so replace the file
                std::fs::remove_file(&path).unwrap();
                std::fs::write(&path, r#"{"macos":[{"version":"9.9.9","url":"https://example.com/x"}]}"#)
                    .unwrap();
            }
        }

        assert!(newest_in(dir.path(), &root, "macos", None).is_err());
    }

    #[test]
    fn only_newer_versions_are_reported() {
        assert_eq!(newer_than("1.0.10", "1.0.9"), Some("1.0.10".to_string()));
        assert_eq!(newer_than("1.0.9", "1.0.9"), None);
        assert_eq!(newer_than("0.9.9", "1.0.0"), None);
        assert_eq!(newer_than("2.0", "1.0.0"), None);
        assert_eq!(newer_than("2.0.0-beta", "1.0.0"), None);
    }
}

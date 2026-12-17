//! Asks a TUF repository whether a newer version of the app has been released.
//! Nothing is downloaded or installed, apart from the signed metadata and the version file.

use std::error::Error;
use std::path::Path;

use serde::Deserialize;
use tough::{IntoVec, RepositoryLoader, TargetName};
use url::Url;

use crate::paths;
#[cfg(target_os = "windows")]
use crate::windows::windows_utils;

// The trusted root metadata of the TUF repository.
// The check is disabled while this file is empty.
const TRUSTED_ROOT: &[u8] = include_bytes!("../resources/tuf/root.json");

// published by .github/workflows/update-metadata.yml
const REPOSITORY_URL: &str = "https://updates.browsers.software/";

const VERSION_TARGET: &str = "latest-version.json";

#[derive(Deserialize)]
struct LatestVersion {
    version: String,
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

/// Compares the released version to the running one.
/// Blocks on network requests, so call it off the UI thread.
pub fn check() -> Result<UpdateStatus, Box<dyn Error>> {
    if !is_available() {
        return Ok(UpdateStatus::Skipped);
    }

    // TUF remembers the metadata it has seen here, to detect rollback attacks
    let datastore = paths::get_cache_root_dir().join("tuf");
    std::fs::create_dir_all(&datastore)?;

    let url = Url::parse(REPOSITORY_URL)?;
    let latest = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()?
        .block_on(fetch_latest_version(TRUSTED_ROOT, url, &datastore))?;

    Ok(match newer_than(&latest, env!("CARGO_PKG_VERSION")) {
        Some(version) => UpdateStatus::Newer(version),
        None => UpdateStatus::UpToDate,
    })
}

async fn fetch_latest_version(
    root: &[u8],
    repository_url: Url,
    datastore: &Path,
) -> Result<String, Box<dyn Error>> {
    let metadata_url = repository_url.join("metadata/")?;
    let targets_url = repository_url.join("targets/")?;
    let repository = RepositoryLoader::new(&root, metadata_url, targets_url)
        .datastore(datastore)
        .load()
        .await?;

    let bytes = repository
        .read_target(&TargetName::new(VERSION_TARGET)?)
        .await?
        .ok_or("repository has no version file")?
        .into_vec()
        .await?;

    Ok(serde_json::from_slice::<LatestVersion>(&bytes)?.version)
}

// None if `latest` is not newer, or either version is not in the "1.2.3" form
fn newer_than(latest: &str, current: &str) -> Option<String> {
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
mod tests {
    use std::collections::HashMap;
    use std::num::NonZeroU64;

    use aws_lc_rs::rand::SystemRandom;
    use aws_lc_rs::signature::Ed25519KeyPair;
    use tough::editor::RepositoryEditor;
    use tough::editor::signed::{PathExists, SignedRole};
    use tough::key_source::{KeySource, LocalKeySource};
    use tough::schema::{KeyHolder, RoleKeys, RoleType, Root};

    use super::*;

    // writes a signed repository announcing `version` into `dir`, returning its root.json
    async fn create_repository(dir: &Path, version: &str) -> Vec<u8> {
        let rng = SystemRandom::new();
        let key_path = dir.join("key.pk8");
        std::fs::write(&key_path, Ed25519KeyPair::generate_pkcs8(&rng).unwrap()).unwrap();
        let keys: Vec<Box<dyn KeySource>> = vec![Box::new(LocalKeySource { path: key_path })];
        let key = keys[0].as_sign().await.unwrap().tuf_key();

        let one = NonZeroU64::new(1).unwrap();
        let expires = "2100-01-01T00:00:00Z".parse().unwrap();
        let key_id = key.key_id().unwrap();
        let roles = [
            RoleType::Root,
            RoleType::Targets,
            RoleType::Snapshot,
            RoleType::Timestamp,
        ]
        .map(|role| {
            let role_keys = RoleKeys {
                keyids: vec![key_id.clone()],
                threshold: one,
                _extra: HashMap::new(),
            };
            (role, role_keys)
        });
        let root = Root {
            spec_version: "1.0.0".to_string(),
            consistent_snapshot: true,
            version: one,
            expires,
            keys: HashMap::from([(key_id, key)]),
            roles: HashMap::from(roles),
            _extra: HashMap::new(),
        };

        let signed_root = SignedRole::new(root.clone(), &KeyHolder::Root(root), &keys, &rng)
            .await
            .unwrap();
        let root_path = dir.join("root.json");
        std::fs::write(&root_path, signed_root.buffer()).unwrap();

        let target_path = dir.join(VERSION_TARGET);
        std::fs::write(&target_path, format!(r#"{{"version":"{version}"}}"#)).unwrap();

        let mut editor = RepositoryEditor::new(&root_path).await.unwrap();
        editor
            .targets_version(one)
            .unwrap()
            .targets_expires(expires)
            .unwrap()
            .snapshot_version(one)
            .snapshot_expires(expires)
            .timestamp_version(one)
            .timestamp_expires(expires)
            .add_target_path(&target_path)
            .await
            .unwrap();
        let repository = editor.sign(&keys).await.unwrap();
        let metadata_dir = dir.join("repository/metadata");
        let targets_dir = dir.join("repository/targets");
        repository.write(metadata_dir).await.unwrap();
        std::fs::create_dir(&targets_dir).unwrap();
        repository
            .copy_target(&target_path, &targets_dir, PathExists::Fail, None)
            .await
            .unwrap();

        signed_root.buffer().clone()
    }

    fn fetch_from(dir: &Path, root: &[u8]) -> Result<String, Box<dyn Error>> {
        let datastore = tempfile::tempdir().unwrap();
        let url = Url::from_directory_path(dir.join("repository")).unwrap();
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(fetch_latest_version(root, url, datastore.path()))
    }

    fn create(dir: &Path, version: &str) -> Vec<u8> {
        tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .unwrap()
            .block_on(create_repository(dir, version))
    }

    #[test]
    fn reads_version_from_signed_repository() {
        let dir = tempfile::tempdir().unwrap();
        let root = create(dir.path(), "9.8.7");

        assert_eq!(fetch_from(dir.path(), &root).unwrap(), "9.8.7");
    }

    #[test]
    fn rejects_repository_signed_with_other_keys() {
        let dir = tempfile::tempdir().unwrap();
        create(dir.path(), "9.8.7");
        let other_dir = tempfile::tempdir().unwrap();
        let other_root = create(other_dir.path(), "9.8.7");

        assert!(fetch_from(dir.path(), &other_root).is_err());
    }

    #[test]
    fn rejects_tampered_version_file() {
        let dir = tempfile::tempdir().unwrap();
        let root = create(dir.path(), "9.8.7");
        for entry in std::fs::read_dir(dir.path().join("repository/targets")).unwrap() {
            let path = entry.unwrap().path();
            if path.to_string_lossy().ends_with(VERSION_TARGET) {
                // copy_target may have linked or copied the source file, so replace the file
                std::fs::remove_file(&path).unwrap();
                std::fs::write(&path, r#"{"version":"9.9.9"}"#).unwrap();
            }
        }

        assert!(fetch_from(dir.path(), &root).is_err());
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

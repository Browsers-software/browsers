//! A signed TUF repository for the tests, with new keys each time.

use std::collections::HashMap;
use std::num::NonZeroU64;
use std::path::Path;

use aws_lc_rs::rand::SystemRandom;
use aws_lc_rs::signature::Ed25519KeyPair;
use tough::editor::RepositoryEditor;
use tough::editor::signed::{PathExists, SignedRole};
use tough::key_source::{KeySource, LocalKeySource};
use tough::schema::{KeyHolder, RoleKeys, RoleType, Root};

/// Writes a signed repository with the targets (name and content) into `dir/repository`,
/// and returns its root.json.
pub(crate) fn create_repository(dir: &Path, targets: &[(&str, &[u8])]) -> Vec<u8> {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(create_repository_async(dir, targets))
}

async fn create_repository_async(dir: &Path, targets: &[(&str, &[u8])]) -> Vec<u8> {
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

    let input_dir = dir.join("input");
    std::fs::create_dir(&input_dir).unwrap();
    let mut target_paths = Vec::new();
    for (name, content) in targets {
        let path = input_dir.join(name);
        std::fs::write(&path, content).unwrap();
        target_paths.push(path);
    }

    let mut editor = RepositoryEditor::new(&root_path).await.unwrap();
    editor
        .targets_version(one)
        .unwrap()
        .targets_expires(expires)
        .unwrap()
        .snapshot_version(one)
        .snapshot_expires(expires)
        .timestamp_version(one)
        .timestamp_expires(expires);
    for path in &target_paths {
        editor.add_target_path(path).await.unwrap();
    }
    let repository = editor.sign(&keys).await.unwrap();
    let metadata_dir = dir.join("repository/metadata");
    let targets_dir = dir.join("repository/targets");
    repository.write(metadata_dir).await.unwrap();
    std::fs::create_dir(&targets_dir).unwrap();
    for path in &target_paths {
        repository
            .copy_target(path, &targets_dir, PathExists::Fail, None)
            .await
            .unwrap();
    }

    signed_root.buffer().clone()
}

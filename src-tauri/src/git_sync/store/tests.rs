use std::path::{Path, PathBuf};
use std::sync::Mutex;

use crate::git_sync::types::{
    GitSyncConfig, GitSyncConfigPatch, GitSyncConflictPolicy, GitSyncRepoMode, GitSyncStore,
};

use super::{
    apply_patch, load_store, record_sync_failure, record_sync_started, record_sync_success,
    save_store, store_path, update_store,
};

fn temp_root() -> PathBuf {
    let root = std::env::temp_dir().join(format!("glyph-git-sync-store-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&root).expect("create temp dir");
    root
}

fn configured_root() -> PathBuf {
    let root = temp_root();
    let config = GitSyncConfig::with_remote(
        "https://github.com/team/repo".to_string(),
        "main".to_string(),
        GitSyncRepoMode::ManagedNewRepo,
    );
    save_store(&root, &config).expect("save store");
    root
}

fn update(root: &Path, change: impl FnOnce(&mut GitSyncConfig)) -> GitSyncConfig {
    update_store(root, &Mutex::new(()), change).expect("update store")
}

fn set_paused(root: &Path, paused: bool) {
    let patch = GitSyncConfigPatch {
        paused: Some(paused),
        ..GitSyncConfigPatch::default()
    };
    update(root, |config| apply_patch(config, patch));
}

fn fail_auto_syncs(root: &Path, count: usize) {
    for _ in 0..count {
        update(root, |config| record_sync_failure(config, "offline", true));
    }
}

#[test]
fn round_trips_store() {
    let root = temp_root();
    let config = GitSyncConfig::with_remote(
        "https://github.com/team/repo".to_string(),
        "main".to_string(),
        GitSyncRepoMode::ManagedNewRepo,
    );
    save_store(&root, &config).expect("save store");

    let loaded = load_store(&root).expect("load store").expect("config");
    assert_eq!(loaded.remote_url, config.remote_url);
    assert_eq!(loaded.branch, config.branch);
    assert_eq!(loaded.conflict_policy, GitSyncConflictPolicy::LocalWins);
}

#[test]
fn adopted_existing_repo_defaults_to_manual_sync() {
    let config = GitSyncConfig::with_remote(
        "https://github.com/team/repo".to_string(),
        "main".to_string(),
        GitSyncRepoMode::AdoptedExistingRepo,
    );
    assert!(!config.enabled);
    assert!(!config.auto_sync_prompted);
}

#[test]
fn rejects_newer_store_version() {
    let root = temp_root();
    let store = GitSyncStore {
        version: 999,
        config: GitSyncConfig::with_remote(
            "https://github.com/team/repo".to_string(),
            "main".to_string(),
            GitSyncRepoMode::ManagedNewRepo,
        ),
    };
    let glyph_dir = root.join(".glyph");
    std::fs::create_dir_all(&glyph_dir).expect("glyph dir");
    let path = glyph_dir.join("git_sync.json");
    let bytes = serde_json::to_vec_pretty(&store).expect("serialize store");
    std::fs::write(path, bytes).expect("write store");

    let error = load_store(&root).expect_err("expected version error");
    assert!(error.contains("unsupported git sync store version"));
}

#[test]
fn settings_changed_during_a_sync_survive_its_outcome() {
    let outcomes: [fn(&mut GitSyncConfig); 2] = [
        |config| record_sync_success(config, 2),
        |config| record_sync_failure(config, "push failed", true),
    ];
    for record_outcome in outcomes {
        let root = configured_root();
        update(&root, |config| record_sync_started(config, 1));
        let patch = GitSyncConfigPatch {
            interval_minutes: Some(45),
            conflict_policy: Some(GitSyncConflictPolicy::RemoteWins),
            paused: Some(true),
            ..GitSyncConfigPatch::default()
        };
        update(&root, |config| apply_patch(config, patch));
        update(&root, record_outcome);

        let saved = load_store(&root).expect("load store").expect("config");
        assert_eq!(saved.interval_minutes, 45);
        assert_eq!(saved.conflict_policy, GitSyncConflictPolicy::RemoteWins);
        assert!(saved.paused);
        assert_eq!(saved.last_attempted_at_ms, Some(1));
    }
}

#[test]
fn user_pause_after_repeated_failures_survives_a_success() {
    let root = configured_root();
    fail_auto_syncs(&root, 3);
    set_paused(&root, true);

    let saved = update(&root, |config| record_sync_success(config, 1));
    assert!(saved.paused);
}

#[test]
fn success_lifts_an_automatic_pause() {
    let root = configured_root();
    fail_auto_syncs(&root, 3);

    let saved = update(&root, |config| record_sync_success(config, 1));
    assert!(!saved.paused);
    assert_eq!(saved.consecutive_auto_sync_failures, 0);
    assert_eq!(saved.last_success_at_ms, Some(1));
    assert_eq!(saved.last_error, None);
}

#[test]
fn repeated_automatic_failures_pause_sync_and_resuming_restarts_the_count() {
    let root = configured_root();
    let is_paused = || {
        load_store(&root)
            .expect("load store")
            .expect("config")
            .paused
    };
    fail_auto_syncs(&root, 2);
    update(&root, |config| {
        record_sync_failure(config, "offline", false)
    });
    assert!(!is_paused());
    fail_auto_syncs(&root, 1);
    assert!(is_paused());

    set_paused(&root, false);
    fail_auto_syncs(&root, 2);
    assert!(!is_paused());
    fail_auto_syncs(&root, 1);
    assert!(is_paused());
}

#[test]
fn damaged_store_is_reported_and_left_alone() {
    let root = configured_root();
    let path = store_path(&root).expect("store path");
    let mut damaged = std::fs::read(&path).expect("read store");
    damaged.pop();
    std::fs::write(&path, &damaged).expect("damage store");

    update_store(&root, &Mutex::new(()), |config| {
        record_sync_success(config, 1)
    })
    .expect_err("expected load error");
    assert_eq!(std::fs::read(&path).expect("read damaged store"), damaged);
}

#[test]
fn missing_store_is_not_recreated() {
    let root = temp_root();
    update_store(&root, &Mutex::new(()), |config| {
        record_sync_success(config, 1)
    })
    .expect_err("expected missing config error");
    assert!(load_store(&root).expect("load store").is_none());
}

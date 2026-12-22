use crate::Core;

use super::service;
use super::types::{
    GitCommitDiff, GitHistoryCommit, GitSyncConfig, GitSyncConfigPatch, GitSyncRunRequest,
    GitSyncStatus,
};

pub fn git_sync_status_read(core: &Core, window: &str) -> Result<GitSyncStatus, String> {
    service::read_status(core.git_sync(), core.space(), window)
}

pub fn git_sync_config_read(core: &Core, window: &str) -> Result<Option<GitSyncConfig>, String> {
    service::read_config(core.space(), window)
}

pub fn git_sync_config_update(
    core: &Core,
    window: &str,
    patch: GitSyncConfigPatch,
) -> Result<GitSyncConfig, String> {
    let space_root = core.space().root_for_window(window)?;
    service::update_git_sync_config(core, core.git_sync(), space_root, window, patch)
}

pub fn git_sync_run(
    core: &Core,
    window: &str,
    request: GitSyncRunRequest,
) -> Result<GitSyncStatus, String> {
    let space_root = core.space().root_for_window(window)?;
    service::run_git_sync(core, core.git_sync(), space_root, window, request)
}

pub fn git_history_list(
    core: &Core,
    window: &str,
    path: String,
    limit: Option<u32>,
) -> Result<Vec<GitHistoryCommit>, String> {
    let space_root = core.space().root_for_window(window)?;
    let rel_path = validate_space_rel_path(&space_root, &path)?;
    ensure_repo_at_space_root(&space_root)?;
    let raw = super::git::file_history(&space_root, &rel_path, limit.unwrap_or(30))?;
    Ok(parse_history_commits(&raw))
}

pub fn git_history_diff(
    core: &Core,
    window: &str,
    path: String,
    commit: GitHistoryCommit,
) -> Result<GitCommitDiff, String> {
    let space_root = core.space().root_for_window(window)?;
    let rel_path = validate_space_rel_path(&space_root, &path)?;
    ensure_repo_at_space_root(&space_root)?;
    validate_commit_hash(&commit.hash)?;
    let diff_path = if commit.rel_path.is_empty() {
        rel_path
    } else {
        validate_space_rel_path(&space_root, &commit.rel_path)?
    };
    let diff = super::git::commit_file_diff(&space_root, &commit.hash, &diff_path)?;
    Ok(GitCommitDiff { commit, diff })
}

pub fn git_history_note_text(
    core: &Core,
    window: &str,
    path: String,
    commit: GitHistoryCommit,
) -> Result<String, String> {
    let space_root = core.space().root_for_window(window)?;
    let rel_path = validate_space_rel_path(&space_root, &path)?;
    ensure_repo_at_space_root(&space_root)?;
    validate_commit_hash(&commit.hash)?;
    let commit_path = if commit.rel_path.is_empty() {
        rel_path
    } else {
        validate_space_rel_path(&space_root, &commit.rel_path)?
    };
    super::git::file_at_commit(&space_root, &commit.hash, &commit_path)
}

fn ensure_repo_at_space_root(space_root: &std::path::Path) -> Result<(), String> {
    match super::git::inspect_repo(space_root)? {
        super::git::RepoInspection::AtRoot { .. } => Ok(()),
        super::git::RepoInspection::Nested { .. } => Err(
            "git history is only available when the repository is rooted at the opened space"
                .to_string(),
        ),
        super::git::RepoInspection::None => {
            Err("git history is only available in a Git repository".to_string())
        }
    }
}

fn validate_space_rel_path(space_root: &std::path::Path, path: &str) -> Result<String, String> {
    crate::paths::join_under(space_root, std::path::Path::new(path))?;
    let rel_path = path.replace('\\', "/");
    if rel_path.to_lowercase().ends_with(".md") {
        Ok(rel_path)
    } else {
        Err("git history is only available for markdown notes".to_string())
    }
}

fn validate_commit_hash(commit: &str) -> Result<(), String> {
    let valid_len = (7..=64).contains(&commit.len());
    let valid_chars = commit.chars().all(|ch| ch.is_ascii_hexdigit());
    if valid_len && valid_chars {
        Ok(())
    } else {
        Err("invalid commit hash".to_string())
    }
}

fn parse_history_commits(raw: &str) -> Vec<GitHistoryCommit> {
    let mut commits = Vec::new();
    let mut fields = raw.split('\0').map(|field| field.trim_start_matches('\n'));

    while let Some(field) = fields.next() {
        if let Some(commit_line) = field.strip_prefix('\u{1e}') {
            commits.extend(parse_history_commit_line(commit_line));
            continue;
        }

        let Some(commit) = commits.last_mut() else {
            continue;
        };
        let Some((added, deleted, rel_path)) = parse_numstat_field(field) else {
            continue;
        };
        let rel_path = if rel_path.is_empty() {
            fields.next();
            fields.next().unwrap_or_default()
        } else {
            rel_path
        };
        if commit.rel_path.is_empty() {
            commit.rel_path = rel_path.to_string();
        }
        let modified = added.min(deleted);
        commit.modified_count = commit.modified_count.saturating_add(modified);
        commit.added_count = commit
            .added_count
            .saturating_add(added.saturating_sub(modified));
        commit.deleted_count = commit
            .deleted_count
            .saturating_add(deleted.saturating_sub(modified));
    }

    commits
}

fn parse_history_commit_line(line: &str) -> Option<GitHistoryCommit> {
    let mut parts = line.splitn(3, '\u{1f}');
    let hash = parts.next()?.to_string();
    let timestamp_ms = parts
        .next()
        .and_then(|value| value.parse::<i64>().ok())
        .unwrap_or(0)
        * 1000;
    let subject = parts.next().unwrap_or_default().to_string();
    Some(GitHistoryCommit {
        hash,
        rel_path: String::new(),
        timestamp_ms,
        subject,
        added_count: 0,
        modified_count: 0,
        deleted_count: 0,
    })
}

fn parse_numstat_field(field: &str) -> Option<(u32, u32, &str)> {
    let mut parts = field.splitn(3, '\t');
    let added = parts.next()?.parse::<u32>().ok()?;
    let deleted = parts.next()?.parse::<u32>().ok()?;
    let rel_path = parts.next()?;
    Some((added, deleted, rel_path))
}

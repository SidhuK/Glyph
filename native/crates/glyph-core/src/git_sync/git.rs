use std::io::Read;
use std::path::{Component, Path};
use std::process::{Command, Stdio};
use std::sync::LazyLock;
use std::thread;
use std::time::{Duration, Instant};

use regex::Regex;

use super::types::{AttachmentStorageMode, GitSyncContext, GitSyncInclusionSettings};
use crate::io_atomic;

const GLYPH_GITIGNORE_START: &str = "# >>> Glyph Git Sync >>>";
const GLYPH_GITIGNORE_END: &str = "# <<< Glyph Git Sync <<<";
const GIT_COMMAND_TIMEOUT: Duration = Duration::from_secs(30);

pub const MAX_FILE_HISTORY_LIMIT: u32 = 100;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RepoInspection {
    None,
    AtRoot {
        branch: Option<String>,
        primary_remote: Option<String>,
    },
    Nested {
        repo_root: String,
    },
}

fn run_command(command: Command) -> Result<(bool, String, String), String> {
    let (success, stdout, stderr) = run_command_raw(command)?;
    Ok((
        success,
        String::from_utf8_lossy(&stdout).trim().to_string(),
        stderr,
    ))
}

fn run_command_raw(mut command: Command) -> Result<(bool, Vec<u8>, String), String> {
    let mut child = command
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GCM_INTERACTIVE", "never")
        .env_remove("GIT_ASKPASS")
        .env_remove("SSH_ASKPASS")
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|error| error.to_string())?;

    let mut stdout_pipe = child
        .stdout
        .take()
        .ok_or_else(|| "failed to capture git stdout".to_string())?;
    let mut stderr_pipe = child
        .stderr
        .take()
        .ok_or_else(|| "failed to capture git stderr".to_string())?;
    let stdout_handle = thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = stdout_pipe.read_to_end(&mut buffer);
        buffer
    });
    let stderr_handle = thread::spawn(move || {
        let mut buffer = Vec::new();
        let _ = stderr_pipe.read_to_end(&mut buffer);
        buffer
    });

    let deadline = Instant::now() + GIT_COMMAND_TIMEOUT;
    let mut poll_interval = Duration::from_millis(1);
    let status = loop {
        match child.try_wait().map_err(|error| error.to_string())? {
            Some(status) => break status,
            None if Instant::now() >= deadline => {
                let _ = child.kill();
                let _ = child.wait();
                let _ = stdout_handle.join();
                let _ = stderr_handle.join();
                return Err("git command timed out".to_string());
            }
            None => {
                thread::sleep(poll_interval);
                poll_interval = (poll_interval * 2).min(Duration::from_millis(50));
            }
        }
    };

    let stdout = stdout_handle
        .join()
        .map_err(|_| "git stdout reader panicked".to_string())?;
    let stderr = stderr_handle
        .join()
        .map_err(|_| "git stderr reader panicked".to_string())?;
    Ok((
        status.success(),
        stdout,
        without_credentials(String::from_utf8_lossy(&stderr).trim()),
    ))
}

fn without_credentials(message: &str) -> String {
    static LOGIN: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"://[^\s/]+@").expect("a valid pattern"));
    LOGIN.replace_all(message, "://").into_owned()
}

pub fn git_is_installed() -> bool {
    static INSTALLED: std::sync::OnceLock<()> = std::sync::OnceLock::new();
    if INSTALLED.get().is_some() {
        return true;
    }
    let installed = match run_command({
        let mut command = Command::new("git");
        command.arg("--version");
        command
    }) {
        Ok((success, _, _)) => success,
        Err(_) => false,
    };
    if installed {
        let _ = INSTALLED.set(());
    }
    installed
}

fn run_git(space_root: &Path, args: &[&str]) -> Result<String, String> {
    let (success, stdout, stderr) = run_command({
        let mut command = Command::new("git");
        command.current_dir(space_root).args(args);
        command
    })?;
    if success {
        Ok(stdout)
    } else if stderr.is_empty() {
        Err(format!("git {} failed", args.join(" ")))
    } else {
        Err(stderr)
    }
}

fn run_git_owned(space_root: &Path, args: Vec<String>) -> Result<String, String> {
    let (success, stdout, stderr) = run_command({
        let mut command = Command::new("git");
        command.current_dir(space_root).args(args.iter());
        command
    })?;
    if success {
        Ok(stdout)
    } else if stderr.is_empty() {
        Err("git command failed".to_string())
    } else {
        Err(stderr)
    }
}

fn run_git_maybe(space_root: &Path, args: &[&str]) -> Result<Option<String>, String> {
    let (success, stdout, _) = run_command({
        let mut command = Command::new("git");
        command.current_dir(space_root).args(args);
        command
    })?;
    if success {
        Ok(Some(stdout))
    } else {
        Ok(None)
    }
}

fn canonical_string(path: &Path) -> Result<String, String> {
    path.canonicalize()
        .map_err(|error| error.to_string())
        .map(|path| path.to_string_lossy().replace('\\', "/"))
}

pub fn inspect_repo(space_root: &Path) -> Result<RepoInspection, String> {
    let top_level = run_git_maybe(space_root, &["rev-parse", "--show-toplevel"])?;
    let Some(top_level) = top_level else {
        return Ok(RepoInspection::None);
    };

    let normalized_space = canonical_string(space_root)?;
    let normalized_repo = canonical_string(Path::new(&top_level))?;
    if normalized_repo != normalized_space {
        return Ok(RepoInspection::Nested {
            repo_root: normalized_repo,
        });
    }

    let branch = current_branch(space_root)?;
    let primary_remote = primary_remote_url(space_root)?;
    Ok(RepoInspection::AtRoot {
        branch,
        primary_remote,
    })
}

pub fn current_branch(space_root: &Path) -> Result<Option<String>, String> {
    let branch = run_git_maybe(space_root, &["rev-parse", "--abbrev-ref", "HEAD"])?;
    Ok(branch.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() || trimmed == "HEAD" {
            None
        } else {
            Some(trimmed.to_string())
        }
    }))
}

fn primary_remote_name(space_root: &Path) -> Result<Option<String>, String> {
    let remotes = run_git_maybe(space_root, &["remote"])?;
    Ok(remotes.and_then(|raw| {
        raw.lines()
            .map(str::trim)
            .find(|line| !line.is_empty())
            .map(ToOwned::to_owned)
    }))
}

pub fn primary_remote_url(space_root: &Path) -> Result<Option<String>, String> {
    let Some(remote_name) = primary_remote_name(space_root)? else {
        return Ok(None);
    };
    let url = run_git_maybe(space_root, &["remote", "get-url", &remote_name])?;
    Ok(url.and_then(|value| {
        let trimmed = value.trim();
        if trimmed.is_empty() {
            None
        } else {
            Some(trimmed.to_string())
        }
    }))
}

pub fn has_remote_named(space_root: &Path, remote_name: &str) -> Result<bool, String> {
    Ok(run_git_maybe(space_root, &["remote", "get-url", remote_name])?.is_some())
}

pub fn has_head_commit(space_root: &Path) -> Result<bool, String> {
    Ok(run_git_maybe(space_root, &["rev-parse", "--verify", "HEAD"])?.is_some())
}

pub fn working_tree_dirty(space_root: &Path) -> Result<bool, String> {
    let status = run_git(space_root, &["status", "--porcelain"])?;
    Ok(!status.trim().is_empty())
}

pub fn working_tree_change_count(space_root: &Path) -> Result<u32, String> {
    let status = run_git(space_root, &["status", "--porcelain"])?;
    Ok(status
        .lines()
        .filter(|line| !line.trim().is_empty())
        .count() as u32)
}

pub fn fetch_remote(space_root: &Path, remote_name: &str, branch: &str) -> Result<(), String> {
    run_git(space_root, &["fetch", remote_name, branch])?;
    Ok(())
}

pub fn remote_branch_exists(
    space_root: &Path,
    remote_name: &str,
    branch: &str,
) -> Result<bool, String> {
    let ref_name = format!("refs/remotes/{remote_name}/{branch}");
    Ok(run_git_maybe(space_root, &["rev-parse", "--verify", &ref_name])?.is_some())
}

pub fn ahead_behind_counts(
    space_root: &Path,
    remote_name: &str,
    branch: &str,
) -> Result<(u32, u32), String> {
    let ref_name = format!("{remote_name}/{branch}");
    if !remote_branch_exists(space_root, remote_name, branch)? {
        return Ok((0, 0));
    }
    let raw = run_git(
        space_root,
        &[
            "rev-list",
            "--left-right",
            "--count",
            &format!("HEAD...{ref_name}"),
        ],
    )?;
    let mut parts = raw.split_whitespace();
    let ahead = parts
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    let behind = parts
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    Ok((ahead, behind))
}

pub fn overlapping_change_risk(
    space_root: &Path,
    remote_name: &str,
    branch: &str,
) -> Result<Option<String>, String> {
    let ref_name = format!("{remote_name}/{branch}");
    if !remote_branch_exists(space_root, remote_name, branch)? {
        return Ok(None);
    }
    let base = run_git(space_root, &["merge-base", "HEAD", &ref_name])?;
    let base = base.trim();
    if base.is_empty() {
        return Ok(None);
    }

    let local = run_git(space_root, &["diff", "--name-only", base, "HEAD"])?;
    let remote = run_git(space_root, &["diff", "--name-only", base, &ref_name])?;

    let local_files = local
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<std::collections::BTreeSet<_>>();
    let remote_files = remote
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<std::collections::BTreeSet<_>>();

    let overlaps = local_files
        .intersection(&remote_files)
        .take(3)
        .copied()
        .collect::<Vec<_>>();

    if overlaps.is_empty() {
        return Ok(None);
    }

    let summary = if overlaps.len() == 1 {
        format!("Both local and remote changed {}", overlaps[0])
    } else {
        format!("Both local and remote changed {}", overlaps.join(", "))
    };
    Ok(Some(summary))
}

fn listed_files(space_root: &Path, args: &[&str]) -> Result<Vec<String>, String> {
    let listed = run_git(space_root, args)?;
    let files = listed.split('\0').filter(|file| !file.is_empty());
    Ok(files.map(ToOwned::to_owned).collect())
}

pub fn unsettled_files(space_root: &Path) -> Result<Vec<String>, String> {
    let args = ["diff", "--name-only", "-z", "--diff-filter=U"];
    listed_files(space_root, &args)
}

fn overwritten_files(space_root: &Path, ref_name: &str) -> Result<Vec<String>, String> {
    let args = [
        "diff",
        "--name-only",
        "-z",
        "--no-renames",
        "--diff-filter=A",
        "HEAD",
        ref_name,
    ];
    let mut overwritten = Vec::new();
    for file in listed_files(space_root, &args)? {
        let in_the_way = Path::new(&file)
            .ancestors()
            .filter(|path| !path.as_os_str().is_empty())
            .map(|path| space_root.join(path))
            .enumerate()
            .any(|(level, path)| {
                path.symlink_metadata()
                    .is_ok_and(|found| level == 0 || !found.is_dir())
            });
        if !in_the_way {
            continue;
        }
        let here = run_git_maybe(space_root, &["hash-object", "--", &file])?;
        let there = run_git(space_root, &["rev-parse", &format!("{ref_name}:{file}")])?;
        if here != Some(there) {
            overwritten.push(file);
        }
    }
    Ok(overwritten)
}

pub fn merge_remote(
    space_root: &Path,
    remote_name: &str,
    branch: &str,
    favor_local: bool,
) -> Result<(), String> {
    let ref_name = format!("refs/remotes/{remote_name}/{branch}");
    let overwritten = overwritten_files(space_root, &ref_name)?;
    if !overwritten.is_empty() {
        return Err(format!(
            "The remote would replace files that are kept out of the sync here: {}",
            overwritten.join(", ")
        ));
    }
    let strategy = if favor_local { "ours" } else { "theirs" };
    let merged = run_git(
        space_root,
        &["merge", "--no-edit", "-X", strategy, &ref_name],
    );
    let Err(error) = merged else {
        return Ok(());
    };
    if run_git_maybe(space_root, &["rev-parse", "--verify", "MERGE_HEAD"])?.is_some() {
        run_git(space_root, &["merge", "--abort"])?;
    }
    Err(error)
}

pub fn push_remote(
    space_root: &Path,
    remote_name: &str,
    branch: &str,
    set_upstream: bool,
) -> Result<(), String> {
    if set_upstream {
        run_git(space_root, &["push", "-u", remote_name, branch])?;
    } else {
        run_git(space_root, &["push", remote_name, branch])?;
    }
    Ok(())
}

pub fn commit_all(space_root: &Path, message: &str) -> Result<(), String> {
    run_git(space_root, &["commit", "-m", message])?;
    Ok(())
}

fn normalize_path_for_gitignore(path: &str) -> Option<String> {
    let normalized = Path::new(path)
        .components()
        .filter_map(|component| match component {
            Component::Normal(part) => Some(part.to_string_lossy().to_string()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/");
    if normalized.is_empty() {
        None
    } else {
        Some(normalized)
    }
}

fn push_unignore_patterns(lines: &mut Vec<String>, raw_path: &str) {
    let Some(path) = normalize_path_for_gitignore(raw_path) else {
        return;
    };
    let mut current = String::new();
    for segment in path.split('/') {
        if !current.is_empty() {
            current.push('/');
        }
        current.push_str(segment);
        lines.push(format!("!{current}/"));
    }
    lines.push(format!("!{path}/**"));
}

fn push_ignore_pattern(lines: &mut Vec<String>, raw_path: &str) {
    if let Some(path) = normalize_path_for_gitignore(raw_path) {
        lines.push(format!("{path}/"));
    }
}

pub fn render_managed_gitignore(
    inclusions: &GitSyncInclusionSettings,
    context: &GitSyncContext,
) -> String {
    let mut lines = vec![GLYPH_GITIGNORE_START.to_string(), ".glyph/".to_string()];

    if !inclusions.include_non_markdown_files {
        lines.extend([
            "*".to_string(),
            "!*/".to_string(),
            "!*.md".to_string(),
            "!.gitignore".to_string(),
        ]);
    }

    match (
        inclusions.include_templates,
        context.templates_folder.as_deref(),
    ) {
        (true, Some(path)) if !inclusions.include_non_markdown_files => {
            push_unignore_patterns(&mut lines, path);
        }
        (false, Some(path)) => {
            push_ignore_pattern(&mut lines, path);
        }
        _ => {}
    }

    if matches!(
        context.attachment_storage_mode,
        Some(AttachmentStorageMode::SpecificFolder)
    ) {
        match (
            inclusions.include_attachments,
            context.attachment_folder.as_deref(),
        ) {
            (true, Some(path)) if !inclusions.include_non_markdown_files => {
                push_unignore_patterns(&mut lines, path);
            }
            (false, Some(path)) => {
                push_ignore_pattern(&mut lines, path);
            }
            _ => {}
        }
    }

    lines.push(GLYPH_GITIGNORE_END.to_string());
    lines.join("\n")
}

pub fn upsert_managed_gitignore(
    space_root: &Path,
    inclusions: &GitSyncInclusionSettings,
    context: &GitSyncContext,
) -> Result<(), String> {
    let path = space_root.join(".gitignore");
    let block = render_managed_gitignore(inclusions, context);
    let existing = match std::fs::read_to_string(&path) {
        Ok(contents) => contents,
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(error) => return Err(error.to_string()),
    };
    let next = if let (Some(start), Some(end)) = (
        existing.find(GLYPH_GITIGNORE_START),
        existing.find(GLYPH_GITIGNORE_END),
    ) {
        let before = existing[..start].trim_end();
        let after = existing[end + GLYPH_GITIGNORE_END.len()..].trim_start();
        match (before.is_empty(), after.is_empty()) {
            (true, true) => format!("{block}\n"),
            (true, false) => format!("{block}\n\n{after}\n"),
            (false, true) => format!("{before}\n\n{block}\n"),
            (false, false) => format!("{before}\n\n{block}\n\n{after}\n"),
        }
    } else if existing.trim().is_empty() {
        format!("{block}\n")
    } else {
        format!("{}\n\n{block}\n", existing.trim_end())
    };
    io_atomic::write_atomic(&path, next.as_bytes()).map_err(|error| error.to_string())
}

pub fn stage_for_sync(space_root: &Path) -> Result<(), String> {
    run_git(space_root, &["add", "-A", "."])?;
    Ok(())
}

pub fn file_history(space_root: &Path, rel_path: &str, limit: u32) -> Result<String, String> {
    run_git_owned(
        space_root,
        vec![
            "log".to_string(),
            "-z".to_string(),
            "--follow".to_string(),
            "--date-order".to_string(),
            format!("-n{}", limit.clamp(1, MAX_FILE_HISTORY_LIMIT)),
            "--format=%x1e%H%x1f%at%x1f%s".to_string(),
            "--numstat".to_string(),
            "--".to_string(),
            rel_path.to_string(),
        ],
    )
}

pub fn commit_file_diff(space_root: &Path, commit: &str, rel_path: &str) -> Result<String, String> {
    run_git_owned(
        space_root,
        vec![
            "show".to_string(),
            "--format=".to_string(),
            "--no-ext-diff".to_string(),
            "--find-renames".to_string(),
            "--patch".to_string(),
            "--no-color".to_string(),
            "--unified=1000000".to_string(),
            commit.to_string(),
            "--".to_string(),
            rel_path.to_string(),
        ],
    )
}

pub fn file_at_commit(space_root: &Path, commit: &str, rel_path: &str) -> Result<String, String> {
    let (success, stdout, stderr) = run_command_raw({
        let mut command = Command::new("git");
        command
            .current_dir(space_root)
            .args(["show", "--no-ext-diff", "--no-textconv"])
            .arg(format!("{commit}:{rel_path}"));
        command
    })?;
    if !success {
        return Err(if stderr.is_empty() {
            "git command failed".to_string()
        } else {
            stderr
        });
    }
    String::from_utf8(stdout).map_err(|_| "this version of the note is not valid UTF-8".to_string())
}

#[cfg(test)]
mod tests {
    use crate::git_sync::types::{AttachmentStorageMode, GitSyncInclusionSettings};

    use super::{inspect_repo, render_managed_gitignore, without_credentials, RepoInspection};

    #[test]
    fn a_login_in_the_remote_address_is_left_out_of_errors() {
        let message = "fatal: unable to access 'https://me:secret@example.com/notes.git/': 403";
        assert_eq!(
            without_credentials(message),
            "fatal: unable to access 'https://example.com/notes.git/': 403"
        );
    }

    #[test]
    fn gitignore_for_markdown_only_excludes_other_files() {
        let block = render_managed_gitignore(
            &GitSyncInclusionSettings::default(),
            &crate::git_sync::types::GitSyncContext {
                templates_folder: Some("templates".to_string()),
                attachment_storage_mode: Some(AttachmentStorageMode::SpecificFolder),
                attachment_folder: Some("assets/images".to_string()),
            },
        );
        assert!(block.contains(".glyph/"));
        assert!(block.contains("!*.md"));
        assert!(block.contains("assets/images/"));
    }

    #[test]
    fn gitignore_unignores_included_folders_when_markdown_only() {
        let block = render_managed_gitignore(
            &GitSyncInclusionSettings {
                include_templates: true,
                include_attachments: true,
                include_non_markdown_files: false,
            },
            &crate::git_sync::types::GitSyncContext {
                templates_folder: Some("config/templates".to_string()),
                attachment_storage_mode: Some(AttachmentStorageMode::SpecificFolder),
                attachment_folder: Some("assets/images".to_string()),
            },
        );
        assert!(block.contains("!config/"));
        assert!(block.contains("!config/templates/**"));
        assert!(block.contains("!assets/images/**"));
    }

    #[test]
    fn gitignore_skips_attachment_specific_rules_outside_specific_folder_mode() {
        let block = render_managed_gitignore(
            &GitSyncInclusionSettings {
                include_templates: true,
                include_attachments: true,
                include_non_markdown_files: false,
            },
            &crate::git_sync::types::GitSyncContext {
                templates_folder: Some("config/templates".to_string()),
                attachment_storage_mode: Some(AttachmentStorageMode::NoteFolder),
                attachment_folder: Some("assets/images".to_string()),
            },
        );
        assert!(block.contains("!config/templates/**"));
        assert!(!block.contains("!assets/images/**"));
        assert!(!block.contains("assets/images/"));

        let note_subfolder_block = render_managed_gitignore(
            &GitSyncInclusionSettings {
                include_templates: true,
                include_attachments: true,
                include_non_markdown_files: false,
            },
            &crate::git_sync::types::GitSyncContext {
                templates_folder: Some("config/templates".to_string()),
                attachment_storage_mode: Some(AttachmentStorageMode::NoteSubfolder),
                attachment_folder: Some("attachments".to_string()),
            },
        );
        assert!(note_subfolder_block.contains("!config/templates/**"));
        assert!(!note_subfolder_block.contains("!attachments/**"));
        assert!(!note_subfolder_block.contains("attachments/"));
    }

    #[test]
    fn inspect_repo_rejects_parent_repo() {
        if !super::git_is_installed() {
            return;
        }
        let root =
            std::env::temp_dir().join(format!("glyph-git-sync-inspect-{}", uuid::Uuid::new_v4()));
        let child = root.join("child");
        std::fs::create_dir_all(&child).expect("create child");
        super::run_git(&root, &["init"]).expect("init repo");
        super::run_git(&root, &["checkout", "-B", "main"]).expect("set branch");

        let result = inspect_repo(&child).expect("inspect repo");
        assert!(matches!(result, RepoInspection::Nested { .. }));
    }

    struct Clones {
        folder: crate::index::TempSpace,
    }

    impl Clones {
        fn new() -> Self {
            let clones = Self {
                folder: crate::index::TempSpace::new(),
            };
            let root = clones.folder.path();
            super::run_git(root, &["init", "--bare", "-b", "main", "remote"]).unwrap();
            clones.join("mine");
            clones.commit("mine", "a.md", "one\n");
            clones.git("mine", &["push", "-u", "origin", "main"]);
            clones.join("theirs");
            clones
        }

        fn join(&self, name: &str) {
            super::run_git(self.folder.path(), &["clone", "remote", name]).unwrap();
            self.git(name, &["checkout", "-B", "main"]);
            self.git(name, &["config", "user.name", "Test"]);
            self.git(name, &["config", "user.email", "test@example.com"]);
        }

        fn at(&self, name: &str) -> std::path::PathBuf {
            self.folder.path().join(name)
        }

        fn git(&self, name: &str, args: &[&str]) -> String {
            super::run_git(&self.at(name), args).unwrap()
        }

        fn commit(&self, name: &str, file: &str, text: &str) {
            std::fs::write(self.at(name).join(file), text).unwrap();
            self.git(name, &["add", "-A", "-f", "."]);
            self.git(name, &["commit", "-m", "change"]);
        }

        fn merge(&self) -> Result<(), String> {
            self.git("theirs", &["push", "origin", "main"]);
            super::fetch_remote(&self.at("mine"), "origin", "main")?;
            super::merge_remote(&self.at("mine"), "origin", "main", true)
        }
    }

    #[test]
    fn a_failed_merge_is_taken_back() {
        let clones = Clones::new();
        clones.commit("theirs", "a.md", "two\n");
        clones.git("mine", &["rm", "a.md"]);
        clones.git("mine", &["commit", "-m", "deleted"]);
        assert!(clones.merge().is_err());
        assert_eq!(clones.git("mine", &["status", "--porcelain"]), "");
    }

    #[test]
    fn files_kept_out_of_the_sync_are_never_overwritten() {
        let clones = Clones::new();
        clones.commit("theirs", "sketch.excalidraw", "theirs");
        clones.commit("mine", ".gitignore", "*.excalidraw\n");
        let sketch = clones.at("mine").join("sketch.excalidraw");
        std::fs::write(&sketch, "mine").unwrap();
        assert!(clones.merge().unwrap_err().contains("sketch.excalidraw"));
        assert_eq!(std::fs::read_to_string(&sketch).unwrap(), "mine");
        std::fs::write(&sketch, "theirs").unwrap();
        assert_eq!(clones.merge(), Ok(()));
    }

    #[test]
    fn unsettled_conflicts_are_found() {
        let clones = Clones::new();
        assert_eq!(super::unsettled_files(&clones.at("mine")), Ok(vec![]));
        clones.commit("theirs", "a.md", "two\n");
        clones.git("theirs", &["push", "origin", "main"]);
        clones.commit("mine", "a.md", "three\n");
        clones.git("mine", &["fetch"]);
        assert!(super::run_git(&clones.at("mine"), &["merge", "origin/main"]).is_err());
        let unsettled = super::unsettled_files(&clones.at("mine"));
        assert_eq!(unsettled, Ok(vec!["a.md".to_owned()]));
    }
}

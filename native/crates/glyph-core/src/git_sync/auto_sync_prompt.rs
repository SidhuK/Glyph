use super::commands::git_sync_config_update;
use super::types::{GitSyncConfigPatch, GitSyncRepoMode, GitSyncStatus, DEFAULT_GIT_SYNC_BRANCH};
use crate::app_core::Core;
use url::Url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AutoSyncPrompt {
    pub remote: Option<String>,
    pub branch: String,
}

impl AutoSyncPrompt {
    pub const TITLE: &'static str = "Enable Git Sync?";
    pub const CONFIRM_LABEL: &'static str = "Enable Automatic Sync";
    pub const CANCEL_LABEL: &'static str = "Not Now";

    pub fn message(&self) -> String {
        let remote = match &self.remote {
            Some(remote) => format!("{remote} ({})", self.branch),
            None => "its remote".to_string(),
        };
        format!("This space is linked to a Git repository at {remote}. Enable automatic sync to commit and push changes on a schedule?")
    }
}

fn without_query(value: &str) -> &str {
    value.split(['?', '#']).next().unwrap_or(value)
}

pub fn redact_remote_url(remote: &str) -> String {
    if remote.starts_with("git@") {
        return without_query(remote).to_string();
    }
    if let Ok(mut url) = Url::parse(remote) {
        if url.set_username("").is_ok() && url.set_password(None).is_ok() {
            url.set_query(None);
            url.set_fragment(None);
            return url.to_string();
        }
    }
    let redacted = remote.split_once("://").map(|(scheme, rest)| {
        let host = match rest.split_once('@') {
            Some((credentials, host)) if !credentials.contains('/') => host,
            _ => rest,
        };
        format!("{scheme}://{host}")
    });
    without_query(redacted.as_deref().unwrap_or(remote)).to_string()
}

pub fn auto_sync_prompt(status: &GitSyncStatus) -> Option<AutoSyncPrompt> {
    let should_prompt = status.configured
        && status.repo_mode == Some(GitSyncRepoMode::AdoptedExistingRepo)
        && !status.auto_sync_prompted;
    should_prompt.then(|| AutoSyncPrompt {
        remote: status
            .remote_url
            .as_deref()
            .or(status.detected_remote_url.as_deref())
            .map(redact_remote_url),
        branch: status
            .branch
            .as_deref()
            .or(status.detected_branch.as_deref())
            .unwrap_or(DEFAULT_GIT_SYNC_BRANCH)
            .to_string(),
    })
}

pub fn git_sync_answer_auto_sync_prompt(
    core: &Core,
    window: &str,
    enable: bool,
) -> Result<(), String> {
    let patch = GitSyncConfigPatch {
        enabled: Some(enable),
        auto_sync_prompted: Some(true),
        ..GitSyncConfigPatch::default()
    };
    git_sync_config_update(core, window, patch).map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hides_credentials_in_remote_urls() {
        assert_eq!(
            redact_remote_url("https://me:secret@example.com/notes.git?token=1#x"),
            "https://example.com/notes.git"
        );
        assert_eq!(
            redact_remote_url("git@example.com:me/notes.git"),
            "git@example.com:me/notes.git"
        );
        assert_eq!(
            redact_remote_url("bad scheme://me:secret@host/notes?token=1"),
            "bad scheme://host/notes"
        );
    }

    #[test]
    fn prompts_once_for_an_adopted_repository() {
        let status = GitSyncStatus {
            configured: true,
            repo_mode: Some(GitSyncRepoMode::AdoptedExistingRepo),
            remote_url: Some("https://me@example.com/notes".to_string()),
            ..GitSyncStatus::default()
        };
        let prompt = auto_sync_prompt(&status).unwrap();
        assert!(prompt
            .message()
            .contains("at https://example.com/notes (main)."));
        let prompted = GitSyncStatus {
            auto_sync_prompted: true,
            ..status
        };
        assert_eq!(auto_sync_prompt(&prompted), None);
    }
}

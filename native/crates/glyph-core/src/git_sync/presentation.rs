use super::types::{GitSyncPhase, GitSyncStatus};
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitSyncTone {
    Idle,
    Healthy,
    Syncing,
    Paused,
    Warning,
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitRepoTone {
    Success,
    Neutral,
    Warning,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GitSyncPresentation {
    pub state: GitSyncState,
    pub headline: String,
    pub phase_label: &'static str,
    pub issue_text: Option<String>,
    pub branch_label: Option<String>,
    pub remote_label: Option<String>,
    pub remote_host: Option<String>,
    pub can_sync_now: bool,
    pub show_resume: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GitSyncState {
    GitMissing,
    NestedRepo,
    Syncing,
    Paused,
    NeedsAttention,
    Ready,
    Manual,
    RepoFound,
    Unavailable,
}

impl GitSyncState {
    pub fn of(status: &GitSyncStatus) -> Self {
        if !status.git_installed {
            Self::GitMissing
        } else if status.unsupported_parent_repo {
            Self::NestedRepo
        } else if status.is_syncing {
            Self::Syncing
        } else if status.paused {
            Self::Paused
        } else if issue_text(status).is_some_and(|text| !text.is_empty()) {
            Self::NeedsAttention
        } else if status.configured && status.enabled {
            Self::Ready
        } else if status.configured {
            Self::Manual
        } else if status.repo_detected {
            Self::RepoFound
        } else {
            Self::Unavailable
        }
    }

    pub fn tone(self) -> GitSyncTone {
        match self {
            Self::GitMissing | Self::NestedRepo | Self::RepoFound => GitSyncTone::Warning,
            Self::Syncing => GitSyncTone::Syncing,
            Self::Paused => GitSyncTone::Paused,
            Self::NeedsAttention => GitSyncTone::Error,
            Self::Ready => GitSyncTone::Healthy,
            Self::Manual | Self::Unavailable => GitSyncTone::Idle,
        }
    }

    pub fn trigger_label(self) -> &'static str {
        match self {
            Self::GitMissing => "Missing",
            Self::NestedRepo => "Unsupported",
            Self::Syncing => "Syncing",
            Self::Paused => "Paused",
            Self::NeedsAttention => "Attention",
            Self::Ready => "Ready",
            Self::Manual => "Manual",
            Self::RepoFound => "Repo found",
            Self::Unavailable => "Git",
        }
    }

    pub fn status_badge(self) -> &'static str {
        match self {
            Self::Unavailable => "Idle",
            state => state.trigger_label(),
        }
    }

    pub fn headline(self) -> &'static str {
        match self {
            Self::GitMissing => "Install Git to enable sync",
            Self::NestedRepo => "This space sits inside another repo",
            Self::Syncing => "Syncing this space",
            Self::Paused => "Auto sync is paused",
            Self::NeedsAttention => "Git Sync needs attention",
            Self::Ready => "Git Sync is ready",
            Self::Manual => "Manual sync only",
            Self::RepoFound => "Repository detected, but not ready to sync",
            Self::Unavailable => "Git Sync unavailable",
        }
    }

    pub fn supporting_copy(self) -> &'static str {
        match self {
            Self::GitMissing => "Glyph uses your system Git install and existing credentials.",
            Self::NestedRepo => {
                "Glyph only supports repositories rooted exactly at the opened space."
            }
            Self::Syncing => {
                "Glyph is running Git in the background. You can keep working while it finishes."
            }
            Self::Paused => {
                "Manual sync still works, and you can resume automatic runs when you’re ready."
            }
            Self::NeedsAttention => {
                "Glyph found something that needs to be resolved before the next safe sync."
            }
            Self::Ready => "This space is connected and ready to back up changes.",
            Self::Manual => {
                "Automatic sync is off. Trigger a sync whenever you want to save a snapshot."
            }
            Self::RepoFound => {
                "Add an origin remote to this repo and Glyph will start tracking it automatically."
            }
            Self::Unavailable => "Open a repo-backed space to sync this workspace.",
        }
    }
}

fn issue_text(status: &GitSyncStatus) -> Option<&str> {
    status
        .conflict_risk
        .as_deref()
        .or(status.preflight_issue.as_deref())
        .or(status.last_error.as_deref())
}

fn remote_host(remote: &str) -> String {
    if let Some(address) = remote.strip_prefix("git@") {
        let host = address.split(':').next().unwrap_or_default();
        return if host.is_empty() { remote } else { host }.to_string();
    }
    Url::parse(remote)
        .ok()
        .and_then(|url| {
            let host = url.host_str()?.to_string();
            Some(match url.port() {
                Some(port) => format!("{host}:{port}"),
                None => host,
            })
        })
        .unwrap_or_else(|| remote.to_string())
}

pub fn phase_label(phase: GitSyncPhase) -> &'static str {
    match phase {
        GitSyncPhase::Idle => "Idle",
        GitSyncPhase::Detecting => "Checking",
        GitSyncPhase::SettingUp => "Preparing",
        GitSyncPhase::Fetching => "Fetching",
        GitSyncPhase::Committing => "Snapshotting",
        GitSyncPhase::Pulling => "Merging",
        GitSyncPhase::Pushing => "Pushing",
        GitSyncPhase::Success => "Complete",
        GitSyncPhase::Error => "Stopped",
    }
}

pub fn repo_state_label(status: &GitSyncStatus) -> &'static str {
    if !status.git_installed {
        "Git not installed"
    } else if status.unsupported_parent_repo {
        "Nested repo unsupported"
    } else if status.configured || status.repo_detected {
        "Git repo detected"
    } else {
        "No repo at space root"
    }
}

pub fn repo_state_tone(status: &GitSyncStatus) -> GitRepoTone {
    if !status.git_installed {
        GitRepoTone::Neutral
    } else if status.unsupported_parent_repo {
        GitRepoTone::Warning
    } else if status.configured || status.repo_detected {
        GitRepoTone::Success
    } else {
        GitRepoTone::Neutral
    }
}

pub fn can_show_git_history(status: &GitSyncStatus) -> bool {
    status.git_installed
        && status.repo_detected
        && status.repo_root_matches_space
        && !status.unsupported_parent_repo
}

pub fn connection_help(status: &GitSyncStatus, configured: bool) -> &'static str {
    if !status.git_installed {
        "Install Git to use Git Sync in repo-backed spaces."
    } else if status.unsupported_parent_repo {
        "This space is inside a larger Git repository. Glyph only supports repos rooted exactly at the opened space."
    } else if configured {
        "Glyph automatically uses the Git repository found at this space root."
    } else if status.repo_detected {
        "Glyph found a repository here, but it still needs an origin remote before sync can start."
    } else {
        "Git Sync becomes available automatically when the opened space already contains a .git repository at its root."
    }
}

pub fn git_sync_presentation(status: &GitSyncStatus) -> GitSyncPresentation {
    let state = GitSyncState::of(status);
    let remote_label = status
        .remote_url
        .clone()
        .or_else(|| status.detected_remote_url.clone());
    let headline = match (&status.message, state) {
        (Some(message), GitSyncState::Syncing) => message.clone(),
        _ => state.headline().to_string(),
    };
    GitSyncPresentation {
        state,
        headline,
        phase_label: phase_label(status.phase),
        issue_text: issue_text(status).map(str::to_string),
        branch_label: status
            .branch
            .clone()
            .or_else(|| status.detected_branch.clone()),
        remote_host: remote_label.as_deref().map(remote_host),
        remote_label,
        can_sync_now: match state {
            GitSyncState::Ready | GitSyncState::Manual => true,
            GitSyncState::Paused => {
                status.conflict_risk.is_none() && status.preflight_issue.is_none()
            }
            _ => false,
        },
        show_resume: state == GitSyncState::Paused,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ready_status() -> GitSyncStatus {
        GitSyncStatus {
            git_installed: true,
            configured: true,
            repo_detected: true,
            repo_root_matches_space: true,
            remote_url: Some("https://github.com/example/notes".to_string()),
            branch: Some("main".to_string()),
            enabled: true,
            auto_sync_prompted: true,
            ..GitSyncStatus::default()
        }
    }

    #[test]
    fn maps_syncing_to_a_non_blocking_message() {
        let presentation = git_sync_presentation(&GitSyncStatus {
            is_syncing: true,
            phase: GitSyncPhase::Pushing,
            message: Some("Pushing to remote".to_string()),
            ..ready_status()
        });
        assert_eq!(presentation.state.tone(), GitSyncTone::Syncing);
        assert_eq!(presentation.state.trigger_label(), "Syncing");
        assert!(presentation
            .state
            .supporting_copy()
            .contains("keep working"));
        assert_eq!(presentation.headline, "Pushing to remote");
    }

    #[test]
    fn disables_manual_sync_when_a_preflight_issue_exists() {
        let presentation = git_sync_presentation(&GitSyncStatus {
            preflight_issue: Some("Detached HEAD".to_string()),
            ..ready_status()
        });
        assert_eq!(presentation.state.tone(), GitSyncTone::Error);
        assert!(!presentation.can_sync_now);
        assert_eq!(presentation.issue_text.as_deref(), Some("Detached HEAD"));
    }

    #[test]
    fn shows_paused_repos_as_resumable() {
        let presentation = git_sync_presentation(&GitSyncStatus {
            paused: true,
            ..ready_status()
        });
        assert_eq!(presentation.state.tone(), GitSyncTone::Paused);
        assert!(presentation.show_resume);
        assert_eq!(presentation.remote_host.as_deref(), Some("github.com"));
        assert_eq!(remote_host("git@example.com:me/notes.git"), "example.com");
    }
}

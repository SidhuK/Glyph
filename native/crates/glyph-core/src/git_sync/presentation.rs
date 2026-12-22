use super::types::GitSyncStatus;
use crate::ui_text::UiText;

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
    pub issue_text: Option<String>,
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

    fn headline_key(self) -> &'static str {
        match self {
            Self::GitMissing => "settings.general:git.headline.gitMissing",
            Self::NestedRepo => "settings.general:git.headline.nestedRepo",
            Self::Syncing => "settings.general:git.headline.syncing",
            Self::Paused => "settings.general:git.headline.paused",
            Self::NeedsAttention => "settings.general:git.headline.needsAttention",
            Self::Ready => "settings.general:git.headline.ready",
            Self::Manual => "settings.general:git.headline.manual",
            Self::RepoFound => "settings.general:git.headline.repoFound",
            Self::Unavailable => "settings.general:git.headline.unavailable",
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

pub fn repo_state_label(status: &GitSyncStatus, text: &dyn UiText) -> String {
    let key = if !status.git_installed {
        "settings.general:git.repository.gitMissing"
    } else if status.unsupported_parent_repo {
        "settings.general:git.repository.nested"
    } else if status.configured || status.repo_detected {
        "settings.general:git.repository.detected"
    } else {
        "settings.general:git.repository.none"
    };
    text.text(key, &[])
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

pub fn connection_help(status: &GitSyncStatus, configured: bool, text: &dyn UiText) -> String {
    let key = if !status.git_installed {
        "settings.general:git.help.gitMissing"
    } else if status.unsupported_parent_repo {
        "settings.general:git.help.nested"
    } else if configured {
        "settings.general:git.help.configured"
    } else if status.repo_detected {
        "settings.general:git.help.needsRemote"
    } else {
        "settings.general:git.help.none"
    };
    text.text(key, &[])
}

pub fn git_sync_presentation(status: &GitSyncStatus, text: &dyn UiText) -> GitSyncPresentation {
    let state = GitSyncState::of(status);
    let headline = match (&status.message, state) {
        (Some(message), GitSyncState::Syncing) => message.clone(),
        _ => text.text(state.headline_key(), &[]),
    };
    GitSyncPresentation {
        state,
        headline,
        issue_text: issue_text(status).map(str::to_string),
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
    use crate::{git_sync::types::GitSyncPhase, ui_text::EnglishText};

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
    fn shows_the_running_step_while_syncing() {
        let status = GitSyncStatus {
            is_syncing: true,
            phase: GitSyncPhase::Pushing,
            message: Some("Pushing to remote".to_string()),
            ..ready_status()
        };
        let presentation = git_sync_presentation(&status, &EnglishText);
        assert_eq!(presentation.state, GitSyncState::Syncing);
        assert_eq!(presentation.headline, "Pushing to remote");
        assert!(!presentation.can_sync_now);
    }

    #[test]
    fn disables_manual_sync_when_a_preflight_issue_exists() {
        let status = GitSyncStatus {
            preflight_issue: Some("Detached HEAD".to_string()),
            ..ready_status()
        };
        let presentation = git_sync_presentation(&status, &EnglishText);
        assert_eq!(presentation.headline, "Git Sync needs attention");
        assert!(!presentation.can_sync_now);
        assert_eq!(presentation.issue_text.as_deref(), Some("Detached HEAD"));
    }

    #[test]
    fn shows_paused_repos_as_resumable() {
        let status = GitSyncStatus {
            paused: true,
            ..ready_status()
        };
        let presentation = git_sync_presentation(&status, &EnglishText);
        assert!(presentation.show_resume);
        assert!(presentation.can_sync_now);
        assert_eq!(repo_state_label(&status, &EnglishText), "Git repo detected");
    }
}

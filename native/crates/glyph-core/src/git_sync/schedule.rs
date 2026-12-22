use std::time::Duration;

use super::auto_sync_prompt::auto_sync_prompt;
use super::types::{GitSyncContext, GitSyncRunMode, GitSyncRunRequest, GitSyncStatus};
use crate::settings::{AppSettings, AttachmentStorageMode};

pub fn auto_sync_interval(status: &GitSyncStatus) -> Option<Duration> {
    let can_sync =
        status.configured && status.enabled && !status.paused && auto_sync_prompt(status).is_none();
    let minutes = u64::from(status.interval_minutes.max(1));
    can_sync.then(|| Duration::from_secs(minutes * 60))
}

impl GitSyncRunRequest {
    pub fn new(
        mode: GitSyncRunMode,
        settings: &AppSettings,
        commit_message: Option<String>,
    ) -> Self {
        let storage_mode = settings.editor.attachment_storage_mode;
        let has_attachment_folder = storage_mode == AttachmentStorageMode::SpecificFolder;
        Self {
            mode,
            context: GitSyncContext {
                templates_folder: settings.templates.folder.clone(),
                attachment_storage_mode: Some(storage_mode),
                attachment_folder: has_attachment_folder
                    .then(|| settings.editor.attachment_folder.clone()),
            },
            commit_message: commit_message.map(|message| message.trim().to_string()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{settings_load, SettingsScope};
    use crate::test_support::TestCore;

    #[test]
    fn syncs_on_a_schedule_only_when_allowed() {
        let ready = GitSyncStatus {
            configured: true,
            enabled: true,
            interval_minutes: 0,
            ..GitSyncStatus::default()
        };
        assert_eq!(auto_sync_interval(&ready), Some(Duration::from_secs(60)));
        let paused = GitSyncStatus {
            paused: true,
            ..ready
        };
        assert_eq!(auto_sync_interval(&paused), None);
        assert_eq!(auto_sync_interval(&GitSyncStatus::default()), None);
    }

    #[test]
    fn requests_name_the_attachment_folder_only_when_used() {
        let core = TestCore::new();
        let mut settings = settings_load(&core, &SettingsScope::Global);
        settings.editor.attachment_folder = "Files".to_string();
        settings.editor.attachment_storage_mode = AttachmentStorageMode::SpaceRoot;
        let request =
            |settings: &AppSettings| GitSyncRunRequest::new(GitSyncRunMode::Auto, settings, None);
        assert_eq!(request(&settings).context.attachment_folder, None);
        settings.editor.attachment_storage_mode = AttachmentStorageMode::SpecificFolder;
        assert_eq!(
            request(&settings).context.attachment_folder.as_deref(),
            Some("Files")
        );
    }
}

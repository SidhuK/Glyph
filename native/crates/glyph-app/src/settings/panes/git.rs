use glyph_core::{
    api::{GitSyncConfigPatch, GitSyncStatus, git_sync_config_update},
    git_sync::{
        presentation::{
            GitRepoTone, connection_help, git_sync_presentation, repo_state_label, repo_state_tone,
        },
        types::{GitSyncConflictPolicy, GitSyncInclusionSettings},
    },
    settings::AttachmentStorageMode,
};
use gpui::{
    AnyElement, App, Context, IntoElement, Render, SharedString, Subscription, Window, div,
    prelude::*, px,
};

use crate::{
    assets::IconName,
    i18n::AppText,
    settings::{
        pane::{Pane, settings_select},
        parts::{
            Section, SettingsButton, SettingsRow, StatusTone, Tone, error_notice, status_pill,
            value_text,
        },
    },
    t,
    theme::ActiveTheme as _,
    ui::{Icon, SelectOption},
};

const INTERVALS: [u32; 4] = [5, 10, 30, 60];

pub(super) struct GitPane {
    pane: Pane,
    status: GitSyncStatus,
    _changes: Option<Subscription>,
}

fn interval_choices(current: u32) -> Vec<u32> {
    let mut choices = INTERVALS.to_vec();
    if let Err(place) = choices.binary_search(&current) {
        choices.insert(place, current);
    }
    choices
}

fn text(key: &str) -> SharedString {
    t!(&format!("settings.general:git.{key}"))
}

fn tone(status: &GitSyncStatus) -> StatusTone {
    match repo_state_tone(status) {
        GitRepoTone::Success => StatusTone::Success,
        GitRepoTone::Neutral => StatusTone::Neutral,
        GitRepoTone::Warning => StatusTone::Warning,
    }
}

impl GitPane {
    pub fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let changes = pane.context.as_ref().map(|context| {
            context.git.update(cx, |git, cx| git.refresh(window, cx));
            cx.observe(&context.git, |_, _, cx| cx.notify())
        });
        Self {
            pane,
            status: GitSyncStatus::default(),
            _changes: changes,
        }
    }

    fn is_usable(&self) -> bool {
        let status = &self.status;
        status.configured && status.repo_detected && !status.unsupported_parent_repo
    }

    fn is_busy(&self, cx: &App) -> bool {
        self.pane.rows.read(cx).saving > 0
    }

    fn save(pane: &Pane, patch: GitSyncConfigPatch, cx: &mut App) {
        pane.save(cx, move |core, window| {
            git_sync_config_update(core, window, patch).map(|_| ())
        });
    }

    fn toggle(
        &self,
        id: &'static str,
        label: SharedString,
        checked: bool,
        patch: impl Fn(bool) -> GitSyncConfigPatch + 'static,
        cx: &App,
    ) -> SettingsRow {
        let pane = self.pane.clone();
        self.pane
            .row(id, label, cx)
            .toggle(checked, move |checked, _, cx| {
                Self::save(&pane, patch(checked), cx);
            })
            .toggle_disabled(!self.is_usable() || self.is_busy(cx))
    }

    fn inclusion(
        &self,
        id: &'static str,
        label: SharedString,
        of: fn(&mut GitSyncInclusionSettings) -> &mut bool,
        cx: &App,
    ) -> SettingsRow {
        let mut inclusions = self.status.inclusions.clone();
        let checked = *of(&mut inclusions);
        let patch = move |checked| {
            let mut inclusions = inclusions.clone();
            *of(&mut inclusions) = checked;
            GitSyncConfigPatch {
                inclusions: Some(inclusions),
                ..GitSyncConfigPatch::default()
            }
        };
        self.toggle(id, label, checked, patch, cx)
    }

    fn remote_help(&self, cx: &App) -> impl IntoElement + use<> {
        let status = &self.status;
        let theme = cx.theme();
        let hint = (status.git_installed && !status.repo_detected).then(|| {
            div()
                .flex()
                .items_center()
                .gap(px(6.))
                .mt(px(6.))
                .text_color(theme.colors.text_secondary)
                .child(Icon::new(IconName::Link01Icon).size(px(14.)))
                .child(text("connection.openRepository"))
        });
        div()
            .child(connection_help(status, status.configured, &AppText))
            .children(hint)
    }

    fn connection(&self, cx: &App) -> Section {
        let status = &self.status;
        let (installed, installed_tone) = match status.git_installed {
            true => ("connection.installed", StatusTone::Success),
            false => ("connection.missing", StatusTone::Warning),
        };
        let availability = self
            .pane
            .row("git-availability", text("connection.availability"), cx)
            .help(text("connection.availabilityHelp"))
            .control(status_pill(installed_tone, text(installed), cx));
        let repository = self
            .pane
            .row("git-repository-state", text("connection.repository"), cx)
            .help(text("connection.repositoryHelp"))
            .control(status_pill(
                tone(status),
                repo_state_label(status, &AppText),
                cx,
            ));
        let remote = self
            .pane
            .row("git-how-it-works", t!("gitSync.remote"), cx)
            .help(self.remote_help(cx));
        let remote = match &status.remote_url {
            Some(url) => remote.control(value_text(IconName::Link01Icon, url, cx)),
            None => remote,
        };
        let branch = status.branch.as_ref().map(|branch| {
            self.pane
                .row("git-branch", text("connection.branch"), cx)
                .help(text("connection.branchHelp"))
                .control(value_text(IconName::GitBranchIcon, branch, cx))
        });
        Section::new(text("connection.title"))
            .description(text("connection.description"))
            .row(availability)
            .row(repository)
            .row(remote)
            .rows(branch)
    }

    fn actions(&self, cx: &App) -> SettingsRow {
        let presentation = git_sync_presentation(&self.status, &AppText);
        let is_busy = self.is_busy(cx);
        let pane = self.pane.clone();
        let resume = presentation.show_resume.then(|| {
            SettingsButton::new("resume-sync", t!("gitSync.resumeAutoSync"), move |_, cx| {
                let patch = GitSyncConfigPatch {
                    paused: Some(false),
                    enabled: Some(true),
                    ..GitSyncConfigPatch::default()
                };
                Self::save(&pane, patch, cx);
            })
            .tone(Tone::Ghost)
            .disabled(is_busy)
        });
        let context = self.pane.context.clone();
        let sync = SettingsButton::new("sync-now", t!("gitSync.sync"), move |window, cx| {
            if let Some(context) = &context {
                context.git.update(cx, |git, cx| git.sync_now(window, cx));
            }
        })
        .disabled(!self.is_usable() || is_busy || !presentation.can_sync_now);
        self.pane
            .row("git-sync-actions", t!("gitSync.actions"), cx)
            .help(presentation.headline)
            .control(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(8.))
                    .children(resume)
                    .child(sync),
            )
    }

    fn sync(&self, cx: &App) -> Section {
        let status = &self.status;
        let is_disabled = !self.is_usable() || self.is_busy(cx);
        let automatic = self
            .toggle(
                "git-automatic-sync",
                text("sync.automatic"),
                status.enabled,
                |enabled| GitSyncConfigPatch {
                    enabled: Some(enabled),
                    ..GitSyncConfigPatch::default()
                },
                cx,
            )
            .help(text("sync.automaticHelp"));
        let messages = self
            .toggle(
                "git-manual-commit-messages",
                t!("gitSync.manualCommitMessages"),
                status.prompt_for_commit_message,
                |ask| GitSyncConfigPatch {
                    prompt_for_commit_message: Some(ask),
                    ..GitSyncConfigPatch::default()
                },
                cx,
            )
            .help(t!("gitSync.manualCommitMessagesDescription"));
        let intervals = interval_choices(status.interval_minutes);
        let intervals = intervals.into_iter().map(|minutes| {
            SelectOption::new(minutes, t!("gitSync.interval.minutes", count = minutes))
        });
        let pane = self.pane.clone();
        let interval = settings_select(
            "git-interval",
            status.interval_minutes,
            intervals.collect(),
            cx,
            move |minutes, _, cx| {
                let patch = GitSyncConfigPatch {
                    interval_minutes: Some(minutes),
                    ..GitSyncConfigPatch::default()
                };
                Self::save(&pane, patch, cx);
            },
        );
        let interval = self
            .pane
            .row("git-sync-interval", t!("gitSync.interval.label"), cx)
            .help(t!("gitSync.interval.description"))
            .control(interval.disabled(is_disabled));
        let issue = git_sync_presentation(status, &AppText).issue_text;
        Section::new(text("sync.title"))
            .description(text("sync.description"))
            .muted(!self.is_usable())
            .row(automatic)
            .row(messages)
            .row(interval)
            .row(self.actions(cx))
            .maybe_element(issue.map(|issue| error_notice(issue, cx).mx(px(14.)).mb(px(12.))))
    }

    fn conflicts(&self, cx: &App) -> Section {
        let policies = [
            (
                GitSyncConflictPolicy::LocalWins,
                t!("gitSync.conflict.options.local_wins"),
                IconName::LaptopIcon,
            ),
            (
                GitSyncConflictPolicy::RemoteWins,
                t!("gitSync.conflict.options.remote_wins"),
                IconName::CloudIcon,
            ),
        ];
        let policies = policies
            .map(|(policy, label, icon)| SelectOption::new(policy, label).icon(Icon::new(icon)));
        let pane = self.pane.clone();
        let policy = settings_select(
            "git-policy",
            self.status.conflict_policy,
            policies.into(),
            cx,
            move |policy, _, cx| {
                let patch = GitSyncConfigPatch {
                    conflict_policy: Some(policy),
                    ..GitSyncConfigPatch::default()
                };
                Self::save(&pane, patch, cx);
            },
        );
        let policy = self
            .pane
            .row("git-conflict-policy", t!("gitSync.conflict.label"), cx)
            .help(t!("gitSync.conflict.description"))
            .control(policy.disabled(!self.is_usable() || self.is_busy(cx)));
        Section::new(t!("gitSync.conflict.sectionTitle"))
            .description(t!("gitSync.conflict.sectionDescription"))
            .muted(!self.is_usable())
            .row(policy)
    }

    fn content(&self, cx: &App) -> Section {
        let mode = self.pane.settings(cx).editor.attachment_storage_mode;
        let attachments = match mode {
            AttachmentStorageMode::SpecificFolder => text("content.attachmentsHelp"),
            _ => t!(
                "settings.general:git.content.attachmentsUnavailable",
                mode = t!("settings.general:space.attachments.options.specific-folder")
            ),
        };
        Section::new(text("content.title"))
            .description(text("content.description"))
            .muted(!self.is_usable())
            .row(
                self.inclusion(
                    "git-include-templates",
                    text("content.templates"),
                    |inclusions| &mut inclusions.include_templates,
                    cx,
                )
                .help(text("content.templatesHelp")),
            )
            .row(
                self.inclusion(
                    "git-include-attachments",
                    text("content.attachments"),
                    |inclusions| &mut inclusions.include_attachments,
                    cx,
                )
                .help(attachments),
            )
            .row(
                self.inclusion(
                    "git-include-non-markdown",
                    text("content.otherFiles"),
                    |inclusions| &mut inclusions.include_non_markdown_files,
                    cx,
                )
                .help(text("content.otherFilesHelp")),
            )
    }
}

impl Render for GitPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let git = self
            .pane
            .context
            .as_ref()
            .map(|context| context.git.read(cx));
        self.status = git
            .and_then(|git| git.status().cloned())
            .unwrap_or_default();
        let error = git.and_then(|git| git.error());
        let error = error.map(|error| error_notice(error, cx).into_any_element());
        let sections = [
            self.connection(cx),
            self.sync(cx),
            self.conflicts(cx),
            self.content(cx),
        ];
        let sections = sections.into_iter().map(IntoElement::into_any_element);
        let content: Vec<AnyElement> = error.into_iter().chain(sections).collect();
        super::frame(&self.pane, content, cx)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_custom_interval_stays_listed_in_order() {
        assert_eq!(interval_choices(10), [5, 10, 30, 60]);
        assert_eq!(interval_choices(15), [5, 10, 15, 30, 60]);
        assert_eq!(interval_choices(120), [5, 10, 30, 60, 120]);
    }
}

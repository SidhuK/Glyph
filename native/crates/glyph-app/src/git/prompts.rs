use glyph_core::{
    api::git_sync_answer_auto_sync_prompt, git_sync::auto_sync_prompt::AutoSyncPrompt,
};
use gpui::{AppContext as _, Context, PromptButton, PromptLevel, Window};

use super::sync::{GitSync, report_failure};
use crate::{i18n::AppText, t, ui::TextPrompt};

impl GitSync {
    pub(super) fn ask_for_auto_sync(
        &self,
        prompt: &AutoSyncPrompt,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let answers = [
            PromptButton::ok(t!("gitSync.autoSyncPrompt.enable")),
            PromptButton::cancel(t!("gitSync.autoSyncPrompt.notNow")),
        ];
        let answer = window.prompt(
            PromptLevel::Info,
            &t!("gitSync.autoSyncPrompt.title"),
            Some(&prompt.message(&AppText)),
            &answers,
            cx,
        );
        let access = self.access.clone();
        cx.spawn_in(window, async move |_, cx| {
            let Ok(answer) = answer.await else {
                return;
            };
            let saved = cx
                .background_spawn(async move {
                    git_sync_answer_auto_sync_prompt(&access.core, &access.window, answer == 0)
                })
                .await;
            let shown = cx.update(|window, cx| {
                if let Err(error) = saved {
                    report_failure(error, window, cx);
                }
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the window closed before the answer was saved");
            }
        })
        .detach();
    }

    pub(super) fn ask_for_commit_message(&self, window: &mut Window, cx: &mut Context<Self>) {
        let git = cx.weak_entity();
        TextPrompt {
            title: t!("gitSync.commitTitle"),
            description: t!("gitSync.commitDescription"),
            value: "".into(),
            placeholder: t!("gitSync.commitMessagePlaceholder"),
            confirm: t!("gitSync.sync"),
            cancel: t!("gitSync.cancel"),
        }
        .open(
            window,
            cx,
            |message| Ok(message.trim().to_owned()),
            move |message, window, cx| {
                let started = git.update(cx, |git, cx| git.commit_and_sync(message, window, cx));
                if let Err(error) = started {
                    tracing::debug!(%error, "the space closed before it was synced");
                }
            },
        );
    }
}

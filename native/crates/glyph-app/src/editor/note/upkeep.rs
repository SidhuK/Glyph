use std::{collections::HashSet, sync::Arc, time::Duration};

use gpui::{App, Context, Window};
use markraft_core::projection::RunContent;
use markraft_gpui::AssetLoader;

use super::NoteEditor;
use crate::{
    editor::{present::is_picture, space::Embed, text::markdown},
    t,
    ui::report_error,
};

const LINK_CHECK_DELAY: Duration = Duration::from_millis(250);

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Mentions {
    links: Vec<String>,
    embeds: Vec<String>,
}

impl NoteEditor {
    fn mentions(&self, cx: &Context<Self>) -> Mentions {
        let Some(view) = &self.view else {
            return Mentions::default();
        };
        let view = view.read(cx);
        let projection = view.projection();
        let mut seen = HashSet::new();
        let mut mentions = Mentions::default();
        let runs = projection.lines().iter().flat_map(|line| line.runs());
        for run in runs {
            let RunContent::Atom(node) = &run.content else {
                continue;
            };
            if Some(node.type_id()) != markdown::types().wiki_link {
                continue;
            }
            let attrs = node.attrs();
            let target = attrs.get("target").and_then(|target| target.as_str());
            let target = target.unwrap_or_default().to_owned();
            let embed = attrs.get("embed").and_then(|embed| embed.as_bool()) == Some(true);
            if is_picture(&target) || !seen.insert((target.clone(), embed)) {
                continue;
            }
            if embed {
                mentions.embeds.push(target.clone());
            }
            mentions.links.push(target);
        }
        mentions
    }

    pub(super) fn check_links(&mut self, again: bool, cx: &mut Context<Self>) {
        self.link_check = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LINK_CHECK_DELAY).await;
            let started = this.update(cx, |editor, cx| {
                let mentions = editor.mentions(cx);
                if !again && editor.mentioned.as_ref() == Some(&mentions) {
                    return None;
                }
                let space = editor.space(cx)?;
                let (links, embeds) = (mentions.links.clone(), mentions.embeds.clone());
                let work = space.run(cx, move |space| {
                    Ok::<_, String>((space.missing_links(links)?, space.embeds(embeds)?))
                });
                Some((mentions, work))
            });
            let Ok(Some((mentions, work))) = started else {
                return;
            };
            match work.await {
                Ok((missing, embeds)) => {
                    this.update(cx, |editor, cx| {
                        editor.mentioned = Some(mentions);
                        editor.show_links(missing, embeds, cx);
                    })
                    .ok();
                }
                Err(error) => tracing::warn!(%error, "the links of the note were not checked"),
            }
        }));
    }

    fn show_links(
        &mut self,
        missing: HashSet<String>,
        embeds: std::collections::HashMap<String, Embed>,
        cx: &mut Context<Self>,
    ) {
        let (Some(presenter), Some(view)) = (&self.presenter, &self.view) else {
            return;
        };
        let changed = presenter.set_unresolved(missing) | presenter.set_embeds(embeds);
        view.update(cx, |view, cx| {
            view.retry_images(cx);
            if changed {
                view.refresh_presentation(cx);
            }
        });
    }

    pub fn picture_loader(&self, cx: &App) -> AssetLoader {
        let host = self.session.read(cx).host().clone();
        Arc::new(move |source: &str| host.picture(source))
    }

    pub(super) fn restore_folded_branches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(space) = self.space(cx) else {
            return;
        };
        let work = space.run(cx, |space| space.folded_branches());
        cx.spawn_in(window, async move |this, cx| {
            let keys = work.await;
            this.update_in(cx, |editor, window, cx| match keys {
                Ok(keys) => editor.fold_branches(&keys, cx),
                Err(error) => {
                    report_error(t!("editor:listCollapse.loadFailed"), &error, window, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    fn fold_branches(&mut self, keys: &[String], cx: &mut Context<Self>) {
        self.refold(
            |outline, folded| {
                let known = outline.branches.iter();
                let wanted = known.filter(|branch| keys.contains(&branch.key));
                folded.branches = wanted.map(|branch| branch.before).collect();
            },
            cx,
        );
        self.kept_branches = self.folded_branch_keys();
    }

    fn folded_branch_keys(&self) -> Vec<String> {
        let Some(presenter) = &self.presenter else {
            return Vec::new();
        };
        let facts = presenter.facts();
        let branches = facts.outline.branches.iter();
        let folded = branches.filter(|branch| facts.folded.branches.contains(&branch.before));
        folded.map(|branch| branch.key.clone()).collect()
    }

    pub(super) fn keep_folded_branches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let keys = self.folded_branch_keys();
        if keys == self.kept_branches {
            return;
        }
        self.kept_branches.clone_from(&keys);
        let Some(space) = self.space(cx) else {
            return;
        };
        let work = space.run(cx, move |space| space.keep_folded_branches(keys));
        cx.spawn_in(window, async move |this, cx| {
            if let Err(error) = work.await {
                this.update_in(cx, |_, window, cx| {
                    report_error(t!("editor:listCollapse.saveFailed"), &error, window, cx);
                })
                .ok();
            }
        })
        .detach();
    }
}

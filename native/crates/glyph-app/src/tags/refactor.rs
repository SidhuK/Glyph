use glyph_core::{
    api::{PlannedNote, TagRefactorPlan, TagRefactorResult, tag_refactor_apply, tag_refactor_plan},
    tag_refactor::presentation::{
        TagRefactorAction, tag_refactor_failures, tag_refactor_summary, tag_refactor_target,
    },
};
use gpui::{App, PromptButton, PromptLevel, SharedString, Window};

use crate::{
    i18n::{AppText, translate},
    shell::ShellContext,
    t,
    ui::{Menu, MenuItem, TextPrompt, Toast, report_error},
};

fn text(key: &str, values: &[(&str, String)]) -> SharedString {
    translate(&format!("shell:tags.refactor.{key}"), None, values)
}

struct Request {
    action: TagRefactorAction,
    from: String,
    to: Option<String>,
}

impl ShellContext {
    pub fn tag_menu(&self, tag: &str, cx: &App) -> Menu {
        let is_busy = self.tags.read(cx).is_refactoring();
        Menu::new().items(TagRefactorAction::ALL.iter().map(|action| {
            let (context, tag, action) = (self.clone(), tag.to_owned(), *action);
            MenuItem::new(text(&format!("{action}Menu"), &[]), move |window, cx| {
                context.refactor_tag(action, &tag, window, cx);
            })
            .disabled(is_busy)
        }))
    }

    pub fn refactor_tag(
        &self,
        action: TagRefactorAction,
        tag: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.tags.read(cx).is_refactoring() {
            return;
        }
        let from = tag.trim_start_matches('#').to_owned();
        if action == TagRefactorAction::Delete {
            return self.plan_refactor(
                Request {
                    action,
                    from,
                    to: None,
                },
                window,
                cx,
            );
        }
        let tags = self.tags.read(cx).tags().iter();
        let known: Vec<String> = tags.map(|tag| tag.tag.clone()).collect();
        let named = [("tag", from.clone())];
        let prompt = TextPrompt {
            title: text(&format!("{action}Title"), &named),
            description: text(&format!("{action}Prompt"), &named),
            placeholder: SharedString::default(),
            value: match action {
                TagRefactorAction::Rename => from.clone().into(),
                _ => SharedString::default(),
            },
            confirm: t!("tags.refactor.continue"),
            cancel: t!("tags.refactor.cancel"),
        };
        let (context, source) = (self.clone(), from.clone());
        prompt.open(
            window,
            cx,
            move |written| {
                tag_refactor_target(action, &source, written, &known)
                    .map_err(|error| error.message(&AppText).into())
            },
            move |to, window, cx| {
                let request = Request {
                    action,
                    from: from.clone(),
                    to: Some(to),
                };
                context.plan_refactor(request, window, cx);
            },
        );
    }

    fn plan_refactor(&self, request: Request, window: &mut Window, cx: &mut App) {
        let saved = self.saves.flush(cx);
        self.finish(saved, window, cx, |context, saved, window, cx| {
            if let Err(error) = saved {
                return report_error(t!("tags.refactor.failed"), &error, window, cx);
            }
            let (from, to) = (request.from.clone(), request.to.clone());
            let plan = context.run(cx, move |core, window| {
                tag_refactor_plan(core, window, from, to)
            });
            context.finish(plan, window, cx, |context, plan, window, cx| match plan {
                Ok(plan) => context.confirm_refactor(request, plan, window, cx),
                Err(error) => report_error(t!("tags.refactor.failed"), &error, window, cx),
            });
        });
    }

    fn confirm_refactor(
        &self,
        request: Request,
        plan: TagRefactorPlan,
        window: &mut Window,
        cx: &mut App,
    ) {
        if plan.notes.is_empty() {
            let toast = if plan.failures.is_empty() {
                Toast::info(t!("tags.refactor.nothing", tag = request.from))
            } else {
                Toast::error(t!("tags.refactor.blocked", tag = request.from))
                    .description(tag_refactor_failures(&plan.failures, &AppText))
            };
            return toast.show(window, cx);
        }
        let action = request.action;
        let title = text(
            &format!("{action}ConfirmTitle"),
            &[
                ("from", request.from.clone()),
                ("to", request.to.clone().unwrap_or_default()),
            ],
        );
        let answer = window.prompt(
            PromptLevel::Warning,
            &title,
            Some(&tag_refactor_summary(action, &plan, &AppText)),
            &[
                PromptButton::ok(text(&format!("{action}Confirm"), &[])),
                PromptButton::cancel(t!("tags.refactor.cancel")),
            ],
            cx,
        );
        let task = cx.spawn(async move |_| answer.await);
        self.finish(task, window, cx, move |context, answer, window, cx| {
            if answer == Ok(0) {
                context.apply_refactor(request, plan, window, cx);
            }
        });
    }

    fn apply_refactor(
        &self,
        request: Request,
        plan: TagRefactorPlan,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.set_refactoring(true, cx);
        let saved = self.saves.flush(cx);
        self.finish(saved, window, cx, move |context, saved, window, cx| {
            if let Err(error) = saved {
                tracing::error!(%error, "notes could not be saved before changing a tag");
                context.set_refactoring(false, cx);
                let reason = t!("noteCollections.unsaved");
                return report_error(t!("tags.refactor.failed"), &reason, window, cx);
            }
            let space = context.space.to_string();
            let notes = plan
                .notes
                .into_iter()
                .map(|note| PlannedNote {
                    path: note.path,
                    mtime_ms: note.mtime_ms,
                })
                .collect();
            let applied = context.run(cx, move |core, window| {
                tag_refactor_apply(core, window, request.from, request.to, notes, space)
            });
            context.finish(applied, window, cx, |context, applied, window, cx| {
                context.set_refactoring(false, cx);
                match applied {
                    Ok(result) => show_result(result, window, cx),
                    Err(error) => report_error(t!("tags.refactor.failed"), &error, window, cx),
                }
            });
        });
    }

    fn set_refactoring(&self, is_refactoring: bool, cx: &mut App) {
        self.tags.update(cx, |tags, cx| {
            tags.is_refactoring = is_refactoring;
            tags.load(cx);
            cx.notify();
        });
    }
}

fn show_result(result: TagRefactorResult, window: &mut Window, cx: &mut App) {
    if let Some(error) = result.icon_error {
        Toast::warning(t!("tags.refactor.iconFailed"))
            .description(error)
            .show(window, cx);
    }
    let changed = result.changed_paths.len();
    if result.failures.is_empty() {
        return Toast::success(t!("tags.refactor.done", count = changed)).show(window, cx);
    }
    let total = changed + result.failures.len();
    Toast::error(t!(
        "tags.refactor.partial",
        changed = changed,
        total = total
    ))
    .description(tag_refactor_failures(&result.failures, &AppText))
    .show(window, cx);
}

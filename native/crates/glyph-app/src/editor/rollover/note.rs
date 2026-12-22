use glyph_core::api::RolloverCandidate;
use gpui::{
    AnyElement, Bounds, Context, FontWeight, IntoElement, MouseButton, Pixels, Window, div, point,
    prelude::*, px, size,
};
use markraft_gpui::Widget;

use super::{DailyNote, Target, TaskPlace, moving, review::review, task_at};
use crate::{
    assets::IconName,
    editor::{EditorMode, note::NoteEditor, widgets::Frame},
    t,
    theme::ActiveTheme as _,
    ui::{
        Button, ButtonSize, ButtonVariant, FloatingSurface, IconButton, Selectable, Toast, popover,
        report_error,
    },
};

const TRIGGER: Pixels = px(32.);
const MOVE_BUTTON: Pixels = px(24.);
const MOVE_GAP: Pixels = px(4.);

impl NoteEditor {
    pub(in crate::editor) fn check_rollover(&mut self, cx: &mut Context<Self>) {
        self.rollover.note = None;
        self.rollover.overdue.clear();
        if self.settings.zen
            || self.mode != EditorMode::Edit
            || self.options.read_only
            || !self.options.surface.has_ribbon()
        {
            return;
        }
        let Some(space) = self.space(cx) else {
            return;
        };
        let work = space.run(cx, |space| {
            let folder = space.settings().daily_notes.folder;
            let note = DailyNote::of(space.path(), folder.as_deref())?;
            let overdue = match note.is_today() {
                true => moving::overdue(space, &note),
                false => Ok(Vec::new()),
            };
            Some((note, overdue))
        });
        self.rollover.loading = Some(cx.spawn(async move |this, cx| {
            let Some((note, overdue)) = work.await else {
                return;
            };
            this.update(cx, |editor, cx| {
                editor.rollover.note = Some(note);
                match overdue {
                    Ok(overdue) => editor.rollover.overdue = overdue,
                    Err(error) => tracing::warn!("cannot list unfinished tasks: {error}"),
                }
                editor.refresh_presentation(cx);
                cx.notify();
            })
            .ok();
        }));
    }

    fn rollover_failed(
        &mut self,
        reason: gpui::SharedString,
        error: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        tracing::warn!("cannot move tasks: {error}");
        report_error(t!("editor:rollover.moveFailed"), &reason, window, cx);
    }

    fn move_tasks(
        &mut self,
        candidates: Vec<RolloverCandidate>,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(space), Some(note)) = (self.space(cx), self.rollover.note.clone()) else {
            return;
        };
        self.rollover.moving = true;
        let work = space.run(cx, move |space| {
            moving::move_to(space, &note, target, &candidates)
        });
        cx.spawn_in(window, async move |this, cx| {
            let moved = work.await;
            this.update_in(cx, |editor, window, cx| {
                editor.rollover.moving = false;
                match moved {
                    Ok(count) => {
                        let title = t!("editor:rollover.moved", count = count);
                        Toast::success(title).show(window, cx);
                        editor.check_rollover(cx);
                    }
                    Err(error) => {
                        let reason = t!("editor:rollover.moveFailedDescription");
                        editor.rollover_failed(reason, &error, window, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn after_saving(
        &mut self,
        of: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        then: impl FnOnce(&mut Self, Vec<RolloverCandidate>, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let (Some(space), Some(note)) = (self.space(cx), self.rollover.note.clone()) else {
            return;
        };
        let saved = self.session.update(cx, |session, cx| session.flush(cx));
        cx.spawn_in(window, async move |this, cx| {
            if let Err(error) = saved.await {
                return this.update_in(cx, |editor, window, cx| {
                    let reason = t!("editor:rollover.saveBeforeMove");
                    editor.rollover_failed(reason, &error, window, cx);
                });
            }
            let found = cx.update(|_, cx| {
                space.run(cx, move |space| {
                    moving::waiting(space, &note, of.as_deref())
                })
            })?;
            let found = found.await;
            this.update_in(cx, |editor, window, cx| match found {
                Ok(found) => then(editor, found, window, cx),
                Err(error) => {
                    let reason = t!("editor:rollover.moveFailedDescription");
                    editor.rollover_failed(reason, &error, window, cx);
                }
            })
        })
        .detach();
    }

    fn review_rollover(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.after_saving(None, window, cx, |_, found, window, cx| {
            if found.is_empty() {
                return;
            }
            let editor = cx.weak_entity();
            window.defer(cx, move |window, cx| {
                review(found, window, cx, move |taken, target, window, cx| {
                    editor
                        .update(cx, |editor, cx| {
                            editor.move_tasks(taken, target, window, cx);
                        })
                        .ok();
                });
            });
        });
    }

    fn move_task(
        &mut self,
        place: TaskPlace,
        target: Target,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let date = self.rollover.note.as_ref().map(|note| note.date.clone());
        self.after_saving(date, window, cx, move |editor, mut found, window, cx| {
            if found.len() != place.total {
                let reason = t!("editor:rollover.itemChanged");
                editor.rollover_failed(reason, "the tasks changed", window, cx);
                return;
            }
            let candidate = found.swap_remove(place.index);
            editor.move_tasks(vec![candidate], target, window, cx);
        });
    }

    pub(in crate::editor) fn rollover_banner(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let count = self.rollover.overdue.len();
        if count == 0 || self.mode != EditorMode::Edit || self.settings.zen {
            return None;
        }
        let editor = cx.entity().downgrade();
        let moving = self.rollover.moving;
        let trigger = popover("rollover")
            .anchor(gpui::Anchor::TopRight)
            .offset(px(6.))
            .trigger(OutlineButton)
            .content(move |_, _, cx| {
                let popover = cx.entity().downgrade();
                let editor = editor.clone();
                let theme = cx.theme();
                FloatingSurface::new()
                    .w(px(224.))
                    .items_center()
                    .gap(px(12.))
                    .px(px(12.))
                    .pt(px(24.))
                    .pb(px(16.))
                    .child(
                        div()
                            .text_size(theme.scale.text.sm)
                            .font_weight(FontWeight::BOLD)
                            .child(t!("editor:rollover.bannerTitle", count = count)),
                    )
                    .child(
                        Button::new("review-rollover", t!("editor:rollover.review"))
                            .icon(IconName::Audit02Icon)
                            .variant(ButtonVariant::Secondary)
                            .size(ButtonSize::ExtraSmall)
                            .disabled(moving)
                            .on_click(move |_, window, cx| {
                                popover
                                    .update(cx, |popover, cx| popover.dismiss(window, cx))
                                    .ok();
                                editor
                                    .update(cx, |editor, cx| editor.review_rollover(window, cx))
                                    .ok();
                            }),
                    )
            });
        Some(trigger.into_any_element())
    }
}

#[derive(IntoElement)]
struct OutlineButton;

impl Selectable for OutlineButton {
    fn selected(self, _: bool) -> Self {
        self
    }

    fn is_selected(&self) -> bool {
        false
    }
}

impl RenderOnce for OutlineButton {
    fn render(self, _: &mut Window, cx: &mut gpui::App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .rounded(theme.radius.md)
            .border_1()
            .border_color(theme.colors.border_default)
            .bg(theme.colors.bg_primary)
            .child(
                IconButton::new("rollover-trigger", IconName::Audit02Icon)
                    .size(TRIGGER - px(2.))
                    .icon_size(theme.scale.icon.md)
                    .color(theme.colors.text_primary)
                    .hint(t!("editor:rollover.bannerLabel")),
            )
    }
}

pub fn move_buttons(frame: &Frame<'_>, cx: &mut gpui::App) -> Vec<Widget> {
    let note = frame.note.read(cx);
    let Some(daily) = note
        .rollover
        .note
        .clone()
        .filter(|_| frame.facts.is_editing())
    else {
        return Vec::new();
    };
    let view = frame.view.read(cx);
    let Some(place) = task_at(view.doc(), view.head()) else {
        return Vec::new();
    };
    let inside = |line: &&markraft_gpui::PlacedLine| line.from > place.before;
    let Some(line) = frame.lines.iter().find(inside) else {
        return Vec::new();
    };
    let right = frame.facts.flow(line.index).map(|flow| flow.own().right);
    let right = right.unwrap_or_default();
    let targets = daily.targets();
    let count = targets.len() as f32;
    let width = MOVE_BUTTON * count + MOVE_GAP * (count - 1.);
    let theme = &frame.facts.theme;
    let buttons = targets.iter().map(|target| {
        let target = *target;
        let note = frame.note.clone();
        let icon = match target {
            Target::Today => IconName::Sun02Icon,
            Target::Tomorrow => IconName::NextWeekIcon,
        };
        div()
            .rounded(theme.radius.md)
            .border_1()
            .border_color(theme.colors.border_default)
            .bg(theme.colors.bg_primary)
            .child(
                IconButton::new(("move-task", target as usize), icon)
                    .size(MOVE_BUTTON - px(2.))
                    .icon_size(theme.scale.icon.sm)
                    .color(theme.colors.text_primary)
                    .hint(target.label())
                    .on_click(move |_, window, cx| {
                        note.update(cx, |note, cx| note.move_task(place, target, window, cx));
                    }),
            )
    });
    let origin = point(
        frame.column.right() - right - width,
        line.text.top() - px(2.) + (line.line_height - MOVE_BUTTON) / 2.,
    );
    vec![Widget {
        bounds: Bounds::new(origin, size(width, MOVE_BUTTON)),
        element: div()
            .flex()
            .gap(MOVE_GAP)
            .block_mouse_except_scroll()
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .children(buttons)
            .into_any_element(),
    }]
}

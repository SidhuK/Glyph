mod chips;
mod field_chips;
mod fields;
mod input;
mod target;
mod toolbar;

use chrono::NaiveDate;
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, IntoElement, Render, Subscription, Window, div,
    prelude::*, px,
};

pub use fields::{TaskFields, TaskFieldsEvent};

use super::{state::Tasks, widgets::SpacePaths};
use crate::theme::{ActiveTheme as _, color::mix};

const ACCENT_SHARE: f32 = 35.;

pub struct QuickAdd {
    tasks: Entity<Tasks>,
    paths: Entity<SpacePaths>,
    fields: Entity<TaskFields>,
    is_creating: bool,
    focus: FocusHandle,
    _changes: [Subscription; 3],
}

impl QuickAdd {
    pub fn new(
        tasks: &Entity<Tasks>,
        paths: &Entity<SpacePaths>,
        due: Option<NaiveDate>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let tags = Some(tasks.read(cx).context().tags.clone());
        let fields = cx.new(|cx| TaskFields::new(tags, due, window, cx));
        fields.update(cx, |fields, cx| fields.focus(window, cx));
        Self {
            _changes: [
                cx.observe(tasks, |_, _, cx| cx.notify()),
                cx.observe(&fields, |_, _, cx| cx.notify()),
                cx.subscribe_in(&fields, window, |form, _, event, window, cx| match event {
                    TaskFieldsEvent::Submit => form.submit(window, cx),
                    TaskFieldsEvent::Cancel => form.cancel(cx),
                }),
            ],
            tasks: tasks.clone(),
            paths: paths.clone(),
            fields,
            is_creating: false,
            focus: cx.focus_handle(),
        }
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.tasks.update(cx, |tasks, cx| tasks.close_quick_add(cx));
    }

    fn can_add(&self, cx: &mut Context<Self>) -> bool {
        let has_target = self
            .tasks
            .update(cx, |tasks, cx| tasks.target(cx))
            .is_some();
        self.fields.read(cx).draft(cx).has_name && has_target && !self.is_creating
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let target = self.tasks.update(cx, |tasks, cx| tasks.target(cx));
        let Some(target) = target.filter(|_| self.can_add(cx)) else {
            return;
        };
        let fields = self.fields.read(cx);
        let (sent, task) = (fields.title_text(cx), fields.task(cx));
        self.is_creating = true;
        cx.notify();
        let added = self
            .tasks
            .update(cx, |tasks, cx| tasks.create(task, target, window, cx));
        cx.spawn_in(window, async move |form, cx| {
            let is_added = matches!(added.await, Ok(true));
            let shown = form.update_in(cx, |form, window, cx| {
                form.is_creating = false;
                if is_added {
                    form.fields
                        .update(cx, |fields, cx| fields.clear(&sent, window, cx));
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the new task form closed while a task was added");
            }
        })
        .detach();
    }
}

impl Render for QuickAdd {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_focused = self.focus.contains_focused(window, cx);
        let texts = self.fields.update(cx, |fields, cx| fields.render_texts(cx));
        let toolbar = self.render_toolbar(window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let border = match is_focused {
            true => mix(
                colors.interactive_accent,
                ACCENT_SHARE,
                colors.border_default,
            ),
            false => colors.border_default,
        };
        div()
            .id("quick-add")
            .debug_selector(|| "quick-add".into())
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .gap(px(2.))
            .mt(px(2.))
            .mb(px(6.))
            .p(px(10.))
            .pl(px(14.))
            .rounded(theme.radius.lg + px(2.))
            .border_1()
            .border_color(border)
            .bg(colors.bg_primary)
            .on_key_down(cx.listener(|form, event: &gpui::KeyDownEvent, _, cx| {
                if event.keystroke.key == "escape" {
                    cx.stop_propagation();
                    form.cancel(cx);
                }
            }))
            .children(texts)
            .child(toolbar)
    }
}

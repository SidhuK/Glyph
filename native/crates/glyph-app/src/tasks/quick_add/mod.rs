mod chips;
mod input;
mod target;
mod toolbar;

use chrono::NaiveDate;
use glyph_core::tasks::{
    create::NewTask,
    quick_add::{QuickAddDraft, QuickAddToken, QuickAddTokenKind, parse_quick_add, without_token},
};
use gpui::{
    AppContext as _, Context, Entity, FocusHandle, IntoElement, Keystroke, Render, Subscription,
    Window, div, prelude::*, px,
};

use super::{state::Tasks, widgets::SpacePaths};
use crate::{
    t,
    theme::{ActiveTheme as _, color::mix},
    ui::{InputEvent, InputState, bare_input, input_keys},
};

const INPUT_HEIGHT: f32 = 28.;
const DESCRIPTION_HEIGHT: f32 = 22.;
const ACCENT_SHARE: f32 = 35.;

pub struct QuickAdd {
    tasks: Entity<Tasks>,
    paths: Entity<SpacePaths>,
    title: Entity<InputState>,
    description: Entity<InputState>,
    default_due: Option<NaiveDate>,
    picked_due: Option<NaiveDate>,
    picked_priority: Option<u8>,
    is_creating: bool,
    focus: FocusHandle,
    _changes: Vec<Subscription>,
}

impl QuickAdd {
    pub fn new(
        tasks: &Entity<Tasks>,
        paths: &Entity<SpacePaths>,
        due: Option<NaiveDate>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("tasks.quickAdd.placeholder")));
        let description =
            cx.new(|cx| InputState::new(window, cx).placeholder(t!("tasks.quickAdd.description")));
        title.update(cx, |title, cx| title.focus(window, cx));
        let mut changes = vec![cx.observe(tasks, |_, _, cx| cx.notify())];
        for input in [&title, &description] {
            changes.push(input_keys(input, window, cx, Self::pressed));
            changes.push(cx.subscribe(input, |_, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        Self {
            tasks: tasks.clone(),
            paths: paths.clone(),
            title,
            description,
            default_due: due,
            picked_due: due,
            picked_priority: None,
            is_creating: false,
            focus: cx.focus_handle(),
            _changes: changes,
        }
    }

    fn draft(&self, cx: &Context<Self>) -> QuickAddDraft {
        let today = self.tasks.read(cx).today();
        parse_quick_add(&self.title.read(cx).value(), today)
    }

    fn pressed(&mut self, key: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        match key.key.as_str() {
            "enter" => self.submit(window, cx),
            "escape" => self.cancel(cx),
            _ => return false,
        }
        true
    }

    fn cancel(&mut self, cx: &mut Context<Self>) {
        self.tasks.update(cx, |tasks, cx| tasks.close_quick_add(cx));
    }

    fn set_title(&mut self, title: String, window: &mut Window, cx: &mut Context<Self>) {
        self.title
            .update(cx, |input, cx| input.set_value(title, window, cx));
        cx.notify();
    }

    fn remove_token(&mut self, token: &QuickAddToken, window: &mut Window, cx: &mut Context<Self>) {
        let title = without_token(&self.title.read(cx).value(), token);
        self.set_title(title, window, cx);
    }

    fn remove_kind(
        &mut self,
        is_kind: fn(QuickAddTokenKind) -> bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let draft = self.draft(cx);
        if let Some(token) = draft.tokens.iter().find(|token| is_kind(token.kind)) {
            self.remove_token(token, window, cx);
        }
    }

    fn choose_due(&mut self, due: Option<NaiveDate>, window: &mut Window, cx: &mut Context<Self>) {
        self.picked_due = due;
        self.remove_kind(|kind| matches!(kind, QuickAddTokenKind::Due(_)), window, cx);
        cx.notify();
    }

    fn choose_priority(
        &mut self,
        priority: Option<u8>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picked_priority = priority;
        self.remove_kind(
            |kind| matches!(kind, QuickAddTokenKind::Priority(_)),
            window,
            cx,
        );
        cx.notify();
    }

    fn add_tag(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value();
        let title = format!("{} #{tag} ", title.trim_end());
        self.set_title(title.trim_start().to_owned(), window, cx);
    }

    fn can_add(&self, draft: &QuickAddDraft, cx: &mut Context<Self>) -> bool {
        let has_target = self
            .tasks
            .update(cx, |tasks, cx| tasks.target(cx))
            .is_some();
        draft.has_name && has_target && !self.is_creating
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft(cx);
        let target = self.tasks.update(cx, |tasks, cx| tasks.target(cx));
        let Some(target) = target.filter(|_| self.can_add(&draft, cx)) else {
            return;
        };
        let sent = self.title.read(cx).value();
        let description = self.description.read(cx).value().trim().to_owned();
        let task = NewTask {
            title: draft.title.trim().to_owned(),
            due: draft.due.or(self.picked_due),
            priority: draft.priority.or(self.picked_priority),
            description: (!description.is_empty()).then_some(description),
        };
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
                    form.clear(&sent, window, cx);
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the new task form closed while a task was added");
            }
        })
        .detach();
    }

    fn clear(&mut self, sent: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.title.read(cx).value() == sent {
            self.set_title(String::new(), window, cx);
        }
        self.description
            .update(cx, |input, cx| input.set_value("", window, cx));
        self.picked_due = self.default_due;
        self.picked_priority = None;
    }
}

impl Render for QuickAdd {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let draft = self.draft(cx);
        let is_focused = self.focus.contains_focused(window, cx);
        let input = self.render_input(&draft, cx);
        let toolbar = self.render_toolbar(&draft, window, cx);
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
            .child(
                div()
                    .relative()
                    .h(px(INPUT_HEIGHT))
                    .line_height(px(INPUT_HEIGHT))
                    .child(input),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .h(px(DESCRIPTION_HEIGHT))
                    .line_height(px(DESCRIPTION_HEIGHT))
                    .text_color(colors.text_secondary)
                    .child(bare_input(&self.description).text_size(theme.scale.text.sm)),
            )
            .child(toolbar)
    }
}

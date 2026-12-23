use chrono::NaiveDate;
use glyph_core::tasks::{
    create::NewTask,
    quick_add::{QuickAddDraft, QuickAddToken, QuickAddTokenKind, parse_quick_add, without_token},
};
use gpui::{
    AnyElement, Context, Entity, EventEmitter, IntoElement, Keystroke, Subscription, Window, div,
    prelude::*, px,
};

use crate::{
    app::day,
    t,
    tags::Tags,
    theme::ActiveTheme as _,
    ui::{GlideArea, InputEvent, InputState, bare_input, input_keys, translated_input},
};

pub(super) const INPUT_HEIGHT: f32 = 28.;
const DESCRIPTION_HEIGHT: f32 = 22.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskFieldsEvent {
    Submit,
    Cancel,
}

pub struct TaskFields {
    pub(super) title: Entity<InputState>,
    pub(super) tags: Option<Entity<Tags>>,
    pub(super) picked_due: Option<NaiveDate>,
    pub(super) picked_priority: Option<u8>,
    description: Entity<InputState>,
    default_due: Option<NaiveDate>,
    pub(super) chip_area: GlideArea,
    _changes: Vec<Subscription>,
}

impl EventEmitter<TaskFieldsEvent> for TaskFields {}

impl TaskFields {
    pub fn new(
        tags: Option<Entity<Tags>>,
        due: Option<NaiveDate>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let title = translated_input(|| t!("tasks.quickAdd.placeholder"), window, cx);
        let description = translated_input(|| t!("tasks.quickAdd.description"), window, cx);
        let mut changes = Vec::new();
        for input in [&title, &description] {
            changes.push(input_keys(input, window, cx, Self::pressed));
            changes.push(cx.subscribe(input, |_, _, event, cx| {
                if matches!(event, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        Self {
            title,
            tags,
            picked_due: due,
            picked_priority: None,
            description,
            default_due: due,
            chip_area: GlideArea::default(),
            _changes: changes,
        }
    }

    pub fn focus(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.title.update(cx, |title, cx| title.focus(window, cx));
    }

    pub fn use_tags(&mut self, tags: Option<Entity<Tags>>) {
        self.tags = tags;
    }

    pub fn draft(&self, cx: &gpui::App) -> QuickAddDraft {
        parse_quick_add(&self.title.read(cx).value(), day(cx).read(cx).today())
    }

    pub fn title_text(&self, cx: &gpui::App) -> String {
        self.title.read(cx).value().to_string()
    }

    pub fn description_text(&self, cx: &gpui::App) -> String {
        self.description.read(cx).value().to_string()
    }

    pub fn choices(&self) -> (Option<NaiveDate>, Option<u8>) {
        (self.picked_due, self.picked_priority)
    }

    pub fn task(&self, cx: &gpui::App) -> NewTask {
        let draft = self.draft(cx);
        let description = self.description.read(cx).value().trim().to_owned();
        NewTask {
            title: draft.title.trim().to_owned(),
            due: draft.due.or(self.picked_due),
            priority: draft.priority.or(self.picked_priority),
            description: (!description.is_empty()).then_some(description),
        }
    }

    pub fn fill(
        &mut self,
        title: String,
        description: String,
        (due, priority): (Option<NaiveDate>, Option<u8>),
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_title(title, window, cx);
        self.description
            .update(cx, |input, cx| input.set_value(description, window, cx));
        self.picked_due = due;
        self.picked_priority = priority;
    }

    pub fn clear(&mut self, sent: &str, window: &mut Window, cx: &mut Context<Self>) {
        let title = match self.title.read(cx).value() {
            typed if typed == sent => String::new(),
            typed => typed.to_string(),
        };
        let choices = (self.default_due, None);
        self.fill(title, String::new(), choices, window, cx);
    }

    fn pressed(&mut self, key: &Keystroke, _: &mut Window, cx: &mut Context<Self>) -> bool {
        match key.key.as_str() {
            "enter" => cx.emit(TaskFieldsEvent::Submit),
            "escape" => cx.emit(TaskFieldsEvent::Cancel),
            _ => return false,
        }
        true
    }

    fn set_title(&mut self, title: String, window: &mut Window, cx: &mut Context<Self>) {
        self.title
            .update(cx, |input, cx| input.set_value(title, window, cx));
        cx.notify();
    }

    pub(super) fn remove_token(
        &mut self,
        token: &QuickAddToken,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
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

    pub(super) fn choose_due(
        &mut self,
        due: Option<NaiveDate>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.picked_due = due;
        self.remove_kind(|kind| matches!(kind, QuickAddTokenKind::Due(_)), window, cx);
        cx.notify();
    }

    pub(super) fn choose_priority(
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

    pub(super) fn add_tag(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        let title = self.title.read(cx).value();
        let title = format!("{} #{tag} ", title.trim_end());
        self.set_title(title.trim_start().to_owned(), window, cx);
    }

    pub fn render_texts(&self, cx: &mut Context<Self>) -> [AnyElement; 2] {
        let draft = self.draft(cx);
        let input = self.render_input(&draft, cx);
        let theme = cx.theme();
        let title = div()
            .relative()
            .h(px(INPUT_HEIGHT))
            .line_height(px(INPUT_HEIGHT))
            .child(input);
        let description = div()
            .h(px(DESCRIPTION_HEIGHT))
            .line_height(px(DESCRIPTION_HEIGHT))
            .text_color(theme.colors.text_secondary)
            .child(
                bare_input(&self.description)
                    .h(px(DESCRIPTION_HEIGHT))
                    .text_size(theme.scale.text.sm),
            );
        [title.into_any_element(), description.into_any_element()]
    }
}

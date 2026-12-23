use glyph_core::{
    dates::iso_date,
    note_properties::tags::tag_label,
    tasks::{
        priority::PriorityLevel,
        quick_add::{QuickAddDraft, QuickAddToken, QuickAddTokenKind},
    },
};
use gpui::{AnyElement, Context, IntoElement, SharedString, Window, div, prelude::*, px};

use super::{
    QuickAdd,
    chips::{calendar_icon, chip, chip_button, chip_remove, icon_button},
};
use crate::{
    assets::IconName,
    t,
    tasks::widgets::{
        date_popover, due_label, due_tone, priority_glyph, priority_label, priority_menu, tag_panel,
    },
    theme::ActiveTheme as _,
    ui::{DropdownMenu, Hint, Icon, Pressable, PriorityGlyph, popover},
};

const CANCEL: f32 = 30.;
const SUBMIT: f32 = 32.;
const SEPARATOR: f32 = 18.;

impl QuickAdd {
    fn render_due(&self, draft: &QuickAddDraft, cx: &mut Context<Self>) -> AnyElement {
        let due = draft.due.or(self.picked_due);
        let today = self.tasks.read(cx).today();
        let theme = cx.theme();
        let (label, ink) = match due.map(iso_date) {
            Some(due) => (due_label(&due, today, cx), due_tone(&due, today, theme)),
            None => (t!("tasks.quickAdd.date"), theme.colors.text_secondary),
        };
        let trigger = chip_button("due", due.is_some(), cx)
            .child(calendar_icon(due, ink, cx))
            .child(label.clone());
        let form = cx.entity();
        let picker = date_popover("due-popover", trigger, due, move |due, window, cx| {
            form.update(cx, |form, cx| form.choose_due(due, window, cx));
        });
        let form = cx.entity();
        let remove = due.is_some().then(|| {
            let remove = move |window: &mut Window, cx: &mut gpui::App| {
                form.update(cx, |form, cx| form.choose_due(None, window, cx));
            };
            chip_remove(&label, remove, cx)
        });
        chip("due-chip", ink, cx)
            .child(picker)
            .children(remove)
            .into_any_element()
    }

    fn render_priority(&self, draft: &QuickAddDraft, cx: &mut Context<Self>) -> AnyElement {
        let priority = draft.priority.or(self.picked_priority);
        let ink = cx.theme().colors.text_secondary;
        let is_set = PriorityLevel::of(priority) != PriorityLevel::None;
        let label = priority_label(priority);
        let trigger = match is_set {
            true => chip_button("priority", true, cx)
                .child(priority_glyph(priority, cx))
                .child(label.clone()),
            false => icon_button("priority", cx)
                .hint(t!("tasks.properties.priority"))
                .child(PriorityGlyph::new(None).size(cx.theme().scale.px(14.))),
        };
        let form = cx.entity();
        let menu = DropdownMenu::new("priority-menu", trigger, move |_, _| {
            let form = form.clone();
            priority_menu(priority, move |priority, window, cx| {
                form.update(cx, |form, cx| form.choose_priority(priority, window, cx));
            })
        });
        let form = cx.entity();
        let remove = is_set.then(|| {
            let remove = move |window: &mut Window, cx: &mut gpui::App| {
                form.update(cx, |form, cx| form.choose_priority(None, window, cx));
            };
            chip_remove(&label, remove, cx)
        });
        chip("priority-chip", ink, cx)
            .child(menu)
            .children(remove)
            .into_any_element()
    }

    fn render_tag(&self, token: &QuickAddToken, cx: &mut Context<Self>) -> AnyElement {
        let text = self.title.read(cx).value();
        let label = SharedString::from(text[token.range.clone()].to_owned());
        let (form, removed) = (cx.entity(), token.clone());
        let remove = move |window: &mut Window, cx: &mut gpui::App| {
            form.update(cx, |form, cx| form.remove_token(&removed, window, cx));
        };
        let ink = cx.theme().colors.palette_purple;
        chip(("tag-chip", token.range.start), ink, cx)
            .child(
                div()
                    .pl(px(9.))
                    .pr(px(4.))
                    .child(tag_label(label.trim_start_matches('#'))),
            )
            .child(chip_remove(&label, remove, cx))
            .into_any_element()
    }

    fn render_tags(&self, draft: &QuickAddDraft, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let tokens: Vec<_> = draft
            .tokens
            .iter()
            .filter(|token| token.kind == QuickAddTokenKind::Tag)
            .collect();
        let text = self.title.read(cx).value();
        let taken: Vec<String> = tokens
            .iter()
            .map(|token| text[token.range.clone()].trim_start_matches('#').to_owned())
            .collect();
        let trigger = icon_button("tag", cx)
            .hint(t!("tasks.properties.tagSearch"))
            .child(Icon::new(IconName::Tag01Icon).size(cx.theme().scale.icon.sm));
        let (tasks, form) = (self.tasks.clone(), cx.entity());
        let picker = popover("tag-popover")
            .offset(px(6.))
            .trigger(trigger)
            .content(move |_, window, cx| {
                let add = move |tag: &str, window: &mut Window, cx: &mut gpui::App| {
                    form.update(cx, |form, cx| form.add_tag(tag, window, cx));
                };
                tag_panel(&tasks, taken, add, window, cx)
            });
        let ink = cx.theme().colors.text_secondary;
        let first = chip("tag-search", ink, cx).child(picker).into_any_element();
        let tags = tokens.into_iter().map(|token| self.render_tag(token, cx));
        std::iter::once(first)
            .chain(tags.collect::<Vec<_>>())
            .collect()
    }

    fn render_actions(&self, can_add: bool, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let (form, submitted) = (cx.entity(), cx.entity());
        let theme = cx.theme();
        let colors = theme.colors;
        let cancel = Pressable::new("cancel")
            .selector("quick-add-cancel")
            .size(px(CANCEL))
            .justify_center()
            .rounded(theme.radius.md + px(2.))
            .text_color(colors.text_tertiary)
            .hover_fill(colors.bg_hover)
            .hover_ink(colors.text_primary)
            .hint(Hint::from(t!("tasks.quickAdd.cancel")).with_keys(vec!["Esc".into()]))
            .child(Icon::new(IconName::Cancel01Icon).size(theme.scale.icon.sm))
            .on_click(move |_, _, cx| form.update(cx, |form, cx| form.cancel(cx)));
        let submit = Pressable::new("submit")
            .selector("quick-add-submit")
            .disabled(!can_add)
            .size(px(SUBMIT))
            .justify_center()
            .rounded(theme.radius.md + px(3.))
            .bg(colors.interactive_accent)
            .text_color(colors.text_inverse)
            .hover_fill(colors.interactive_accent_hover)
            .hint(Hint::from(t!("tasks.quickAdd.add")).with_keys(vec!["↵".into()]))
            .child(
                Icon::new(IconName::ArrowUp02Icon)
                    .size(theme.scale.icon.md)
                    .color(colors.text_inverse),
            )
            .on_click(move |_, window, cx| {
                submitted.update(cx, |form, cx| form.submit(window, cx));
            });
        div()
            .flex()
            .flex_none()
            .ml_auto()
            .items_center()
            .gap(px(6.))
            .child(cancel)
            .child(submit)
    }

    pub(super) fn render_toolbar(
        &self,
        draft: &QuickAddDraft,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let can_add = self.can_add(draft, cx);
        let due = self.render_due(draft, cx);
        let priority = self.render_priority(draft, cx);
        let tags = self.render_tags(draft, cx);
        let target = self.render_target(cx);
        let actions = self.render_actions(can_add, cx);
        let separator = cx.theme().colors.border_light;
        div()
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(6.))
            .mt(px(8.))
            .child(due)
            .child(priority)
            .children(tags)
            .child(
                div()
                    .flex_none()
                    .w(px(1.))
                    .h(px(SEPARATOR))
                    .mx(px(2.))
                    .bg(separator),
            )
            .child(target)
            .child(actions)
    }
}

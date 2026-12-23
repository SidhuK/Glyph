use glyph_core::{
    dates::iso_date,
    note_properties::tags::tag_label,
    tasks::{
        priority::PriorityLevel,
        quick_add::{QuickAddDraft, QuickAddToken, QuickAddTokenKind},
    },
};
use gpui::{AnyElement, Context, SharedString, Window, div, prelude::*, px};

use super::{
    TaskFields,
    chips::{calendar_icon, chip, chip_button, chip_remove, icon_button},
};
use crate::{
    app::day,
    assets::IconName,
    t,
    tasks::widgets::{
        date_popover, due_label, due_tone, priority_glyph, priority_label, priority_menu, tag_panel,
    },
    theme::ActiveTheme as _,
    ui::{DropdownMenu, Icon, PriorityGlyph, popover},
};

impl TaskFields {
    fn render_due(&self, draft: &QuickAddDraft, cx: &mut Context<Self>) -> AnyElement {
        let due = draft.due.or(self.picked_due);
        let today = day(cx).read(cx).today();
        let theme = cx.theme();
        let (label, ink) = match due.map(iso_date) {
            Some(due) => (due_label(&due, today, cx), due_tone(&due, today, theme)),
            None => (t!("tasks.quickAdd.date"), theme.colors.text_secondary),
        };
        let trigger = chip_button("due", due.is_some(), cx)
            .label(t!("tasks.properties.dueLabel", value = label.clone()))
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
                .label(t!("tasks.properties.priorityLabel", value = label.clone()))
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
        let form = cx.entity();
        let picker = self.tags.clone().map(|tags| {
            popover("tag-popover")
                .offset(px(6.))
                .trigger(trigger)
                .content(move |_, window, cx| {
                    let add = move |tag: &str, window: &mut Window, cx: &mut gpui::App| {
                        form.update(cx, |form, cx| form.add_tag(tag, window, cx));
                    };
                    tag_panel(&tags, taken, add, window, cx)
                })
        });
        let ink = cx.theme().colors.text_secondary;
        let first =
            picker.map(|picker| chip("tag-search", ink, cx).child(picker).into_any_element());
        let tags = tokens.into_iter().map(|token| self.render_tag(token, cx));
        first.into_iter().chain(tags.collect::<Vec<_>>()).collect()
    }

    pub fn render_chips(&self, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let draft = self.draft(cx);
        let mut chips = vec![
            self.render_due(&draft, cx),
            self.render_priority(&draft, cx),
        ];
        chips.extend(self.render_tags(&draft, cx));
        chips
    }
}

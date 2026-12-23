use std::{collections::HashMap, time::Duration};

use glyph_core::{
    dates::iso_date,
    note_properties::tags::tag_label,
    tasks::{
        priority::PriorityLevel,
        quick_add::{QuickAddDraft, QuickAddToken, QuickAddTokenKind},
    },
};
use gpui::{AnyElement, Context, ElementId, SharedString, Window, div, point, prelude::*, px};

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
    theme::{
        ActiveTheme as _,
        motion::{CHIP_IN, Curve},
    },
    ui::{DropdownMenu, Icon, PriorityGlyph, arrival, drift, glide, popover},
};

const CHIP_SLIDE: Duration = Duration::from_millis(220);
const CHIP_DROP: f32 = -10.;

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

    fn render_tag(
        &self,
        token: &QuickAddToken,
        label: SharedString,
        key: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let entering = (ElementId::from("entering"), key.clone());
        let shown = arrival(entering, CHIP_IN, Duration::ZERO, window, cx);
        let (form, removed) = (cx.entity(), token.clone());
        let remove = move |window: &mut Window, cx: &mut gpui::App| {
            form.update(cx, |form, cx| form.remove_token(&removed, window, cx));
        };
        let ink = cx.theme().colors.palette_purple;
        let tag = chip((ElementId::from("tag-chip"), key), ink, cx)
            .child(
                div()
                    .pl(px(9.))
                    .pr(px(4.))
                    .child(tag_label(label.trim_start_matches('#'))),
            )
            .child(chip_remove(&label, remove, cx));
        drift(tag, shown, point(px(0.), px(CHIP_DROP * (1. - shown)))).into_any_element()
    }

    fn render_tags(
        &self,
        draft: &QuickAddDraft,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<(SharedString, AnyElement)> {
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
        let mut chips: Vec<_> = first
            .map(|chip| ("tag-search".into(), chip))
            .into_iter()
            .collect();
        let mut seen: HashMap<&str, usize> = HashMap::new();
        for token in tokens {
            let tag = &text[token.range.clone()];
            let nth = seen.entry(tag).or_default();
            let key = SharedString::from(format!("{tag}-{nth}"));
            *nth += 1;
            let chip = self.render_tag(token, tag.to_owned().into(), key.clone(), window, cx);
            chips.push((key, chip));
        }
        chips
    }

    pub fn render_chips(&self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let draft = self.draft(cx);
        let mut chips = vec![
            ("due".into(), self.render_due(&draft, cx)),
            ("priority".into(), self.render_priority(&draft, cx)),
        ];
        chips.extend(self.render_tags(&draft, window, cx));
        let slide = (CHIP_SLIDE, Curve::SpringSmooth);
        let chips = chips.into_iter().map(|(key, chip)| {
            glide((ElementId::from("chip"), key), &self.chip_area, slide, chip).into_any_element()
        });
        let marker = self.chip_area.marker().into_any_element();
        std::iter::once(marker).chain(chips).collect()
    }
}

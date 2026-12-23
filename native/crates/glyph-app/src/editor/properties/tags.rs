use glyph_core::note_properties::tags::{normalize_tag_token, tag_label, tag_suggestions};
use gpui::{AnyElement, Context, FontWeight, MouseButton, Window, div, prelude::*, px};

use super::{edit::Part, panel::PropertiesPanel, row::ROW};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{Chip, FocusRing as _, Hinted as _, Icon, bare_input, report_error},
};

const SUGGESTIONS: usize = 8;
const CHIP_TO_TEXT: f32 = 20. / 14.;

impl PropertiesPanel {
    pub(super) fn add_tag(
        &mut self,
        id: usize,
        text: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Err(error) = self.try_add_tag(id, text, cx) {
            report_error(t!("editor:properties.failed"), &error, window, cx);
        }
    }

    pub(super) fn try_add_tag(
        &mut self,
        id: usize,
        text: &str,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        self.catch_up(cx);
        let held = self.row(id).map(|row| &row.property.value_list);
        let new = normalize_tag_token(text);
        let Some(tag) = new.filter(|tag| held.is_some_and(|held| !held.contains(tag))) else {
            return Ok(());
        };
        self.try_change(id, |property| property.value_list.push(tag), cx)
    }

    fn remove_tag(&mut self, id: usize, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.change(
            id,
            |property| {
                property.value_list.retain(|held| held != tag);
                property.value_text = None;
            },
            window,
            cx,
        );
    }

    pub(super) fn remove_last_tag(
        &mut self,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let empty = self
            .editing(id, Part::Tag)
            .is_some_and(|editing| editing.state.read(cx).value().is_empty());
        let last = self.row(id).and_then(|row| row.property.value_list.last());
        match last.cloned().filter(|_| empty) {
            Some(last) => {
                self.remove_tag(id, &last, window, cx);
                true
            }
            None => false,
        }
    }

    pub(super) fn take_tag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editing) = &self.editing else {
            return;
        };
        let (row, state) = (editing.row, editing.state.clone());
        let text = state.read(cx).value().to_string();
        state.update(cx, |state, cx| state.set_value("", window, cx));
        for tag in text.split(',') {
            self.add_tag(row, tag, window, cx);
        }
    }

    pub(super) fn tags_cell(
        &self,
        id: usize,
        _: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let theme = cx.theme().clone();
        let tags = &self.row(id)?.property.value_list;
        let height = theme.scale.text.base * CHIP_TO_TEXT;
        let chips = tags.iter().enumerate().map(|(index, tag)| {
            let removed = tag.clone();
            let shown = tag.trim_start_matches('#');
            Chip::tag(("property-tag", index), shown, cx).on_remove(
                cx.listener(move |panel, _, window, cx| panel.remove_tag(id, &removed, window, cx)),
            )
        });
        let chips: Vec<_> = chips.collect();
        let editing = self.editing(id, Part::Tag);
        let field = div()
            .id(("property-tags", id))
            .flex()
            .flex_wrap()
            .items_center()
            .gap(px(4.))
            .w_full()
            .min_h(px(ROW))
            .py((px(ROW) - height) / 2.)
            .cursor_text()
            .on_click(cx.listener(move |panel, _, window, cx| panel.edit_tag(id, window, cx)))
            .children(chips)
            .map(|field| match editing {
                Some(editing) => field.child(
                    div()
                        .flex()
                        .items_center()
                        .flex_1()
                        .min_w(px(24.))
                        .h(px(20.))
                        .child(bare_input(&editing.state).text_size(theme.scale.text.sm)),
                ),
                None if tags.is_empty() => field.tab_index(0).inner_focus_ring(cx).child(
                    div()
                        .text_color(theme.colors.text_placeholder)
                        .child(t!("editor:properties.addTag")),
                ),
                None => field.child(
                    div()
                        .id(("add-tag", id))
                        .flex()
                        .flex_none()
                        .items_center()
                        .justify_center()
                        .size(height)
                        .rounded(theme.radius.sm)
                        .border_1()
                        .border_color(theme.colors.border_default)
                        .text_color(theme.colors.text_tertiary)
                        .hover(|style| style.text_color(theme.colors.text_primary))
                        .tab_index(0)
                        .inner_focus_ring(cx)
                        .child(Icon::new(IconName::PlusSignIcon).size(theme.scale.icon.xs))
                        .on_click(cx.listener(move |panel, _, window, cx| {
                            cx.stop_propagation();
                            panel.edit_tag(id, window, cx);
                        }))
                        .hinted(t!("editor:properties.addTag")),
                ),
            });
        let draft = editing.map(|editing| editing.state.read(cx).value().to_string());
        let found = draft.map(|draft| tag_suggestions(&self.tags, tags, &draft, SUGGESTIONS));
        let suggested = found
            .filter(|found| !found.is_empty())
            .map(|found| self.suggested_tags(id, found, cx));
        Some(
            div()
                .flex()
                .flex_col()
                .w_full()
                .child(field)
                .children(suggested)
                .into_any_element(),
        )
    }

    fn suggested_tags(
        &self,
        id: usize,
        found: Vec<glyph_core::api::TagCount>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let chips = found.into_iter().enumerate().map(|(index, tag)| {
            let chosen = tag.tag.clone();
            div()
                .id(("suggested-tag", index))
                .flex()
                .items_center()
                .gap(px(4.))
                .h(px(22.))
                .px(px(6.))
                .rounded(theme.radius.sm)
                .bg(fade(colors.bg_primary, 44.))
                .text_color(colors.text_secondary)
                .cursor_pointer()
                .hover(|style| {
                    style
                        .bg(fade(colors.interactive_accent, 8.))
                        .text_color(colors.text_primary)
                })
                .child(tag_label(&tag.tag))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .justify_center()
                        .min_w(px(16.))
                        .h(px(16.))
                        .px(px(4.))
                        .rounded(theme.radius.md)
                        .bg(fade(colors.bg_secondary, 82.))
                        .text_size(theme.scale.text.xs)
                        .text_color(colors.text_tertiary)
                        .child(tag.direct_count.to_string()),
                )
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |panel, _, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        if let Some(editing) = &panel.editing {
                            let state = editing.state.clone();
                            state.update(cx, |state, cx| state.set_value("", window, cx));
                        }
                        panel.add_tag(id, &chosen, window, cx);
                    }),
                )
        });
        let chips: Vec<_> = chips.collect();
        div()
            .flex()
            .flex_col()
            .gap(px(4.))
            .pt(px(2.))
            .child(
                div()
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_secondary)
                    .child(t!("editor:properties.suggestedTags")),
            )
            .child(div().flex().flex_wrap().gap(px(4.)).children(chips))
    }
}

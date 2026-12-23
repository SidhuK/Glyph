use glyph_core::{
    dates::{format_date_text, iso_date, parse_display_date},
    note_text::wiki_link::{WikiLink, wiki_link_spans},
};
use gpui::{AnyElement, AppContext as _, Context, SharedString, Window, div, prelude::*, px};

use super::{
    edit::Part,
    panel::{PropertiesEvent, PropertiesPanel},
    row::ROW,
    trigger::Trigger,
};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{
        DatePicker, DatePickerEvent, FloatingSurface, FocusRing as _, Icon, IconButton, Switch,
        bare_input, popover,
    },
};

const EMPTY: &str = "—";

impl PropertiesPanel {
    pub(super) fn value_cell(
        &mut self,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let property = &self.row(id)?.property;
        match property.kind.as_str() {
            "status" | "priority" => self.workflow_cell(id, cx),
            "checkbox" => Some(self.checkbox_cell(id, cx)),
            "tags" => self.tags_cell(id, window, cx),
            "date" => self.date_cell(id, cx),
            _ => self.text_cell(id, cx),
        }
    }

    fn checkbox_cell(&self, id: usize, cx: &mut Context<Self>) -> AnyElement {
        let property = self.row(id).map(|row| &row.property);
        let checked = property.and_then(|property| property.value_bool) == Some(true);
        let panel = cx.entity().downgrade();
        Switch::new(
            ("property-switch", id),
            checked,
            move |checked, window, cx| {
                panel
                    .update(cx, |panel, cx| {
                        let set = |property: &mut glyph_core::api::NoteProperty| {
                            property.value_bool = Some(checked);
                        };
                        panel.change(id, set, window, cx);
                    })
                    .ok();
            },
        )
        .small()
        .into_any_element()
    }

    fn date_cell(&self, id: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let text = self
            .row(id)?
            .property
            .value_text
            .clone()
            .unwrap_or_default();
        let shown = format_date_text(&text, self.dates);
        let blank = shown.trim().is_empty();
        let face = div()
            .id(("property-date", id))
            .flex()
            .max_w_full()
            .items_center()
            .h(px(ROW))
            .text_color(match blank {
                true => theme.colors.text_tertiary,
                false => theme.colors.text_primary,
            })
            .cursor_pointer()
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(div().min_w_0().truncate().child(match blank {
                true => EMPTY.to_owned(),
                false => shown,
            }));
        let panel = cx.entity().downgrade();
        let picker = popover(("property-date-picker", id))
            .max_w_full()
            .trigger(Trigger::new(face))
            .content(move |_, window, cx| {
                let held = cx.entity().downgrade();
                let date = parse_display_date(&text);
                let panel = panel.clone();
                let framed = window.use_keyed_state("date-picker", cx, |window, cx| {
                    let picker = cx.new(|cx| match date {
                        Some(_) => DatePicker::new(date, cx).removable(),
                        None => DatePicker::new(date, cx),
                    });
                    let events =
                        cx.subscribe_in(&picker, window, move |_, _, event, window, cx| {
                            let text = match event {
                                DatePickerEvent::Selected(date) => iso_date(*date),
                                DatePickerEvent::Removed => String::new(),
                            };
                            let set = |property: &mut glyph_core::api::NoteProperty| {
                                property.value_text = Some(text);
                            };
                            panel
                                .update(cx, |panel, cx| panel.change(id, set, window, cx))
                                .ok();
                            held.update(cx, |held, cx| held.dismiss(window, cx)).ok();
                        });
                    cx.on_next_frame(window, |held: &mut FramedPicker, window, cx| {
                        let focus = gpui::Focusable::focus_handle(held.picker.read(cx), cx);
                        focus.focus(window, cx);
                    });
                    FramedPicker {
                        picker,
                        _events: events,
                    }
                });
                framed.into_any_element()
            });
        Some(picker.into_any_element())
    }

    fn text_cell(&self, id: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme().clone();
        if let Some(editing) = self.editing(id, Part::Text) {
            let field = div()
                .relative()
                .flex()
                .items_center()
                .w_full()
                .h(px(ROW))
                .child(bare_input(&editing.state).text_size(theme.scale.text.sm))
                .children(self.link_menu(id, cx));
            return Some(field.into_any_element());
        }
        let property = &self.row(id)?.property;
        let text = property.value_text.clone().unwrap_or_default();
        let edit = cx.listener(move |panel, _: &gpui::ClickEvent, window, cx| {
            panel.edit_text(id, window, cx);
        });
        if property.kind == "text" && wiki_link_spans(&text).next().is_some() {
            let shown = div()
                .flex()
                .items_center()
                .gap(px(4.))
                .min_h(px(ROW))
                .child(div().min_w_0().child(self.linked_text(id, &text, cx)))
                .child(
                    IconButton::new(("edit-property", id), IconName::Edit)
                        .size(px(20.))
                        .icon_size(theme.scale.icon.xs)
                        .color(theme.colors.text_tertiary)
                        .hint(t!("menu:submenus.edit"))
                        .on_click(edit),
                );
            return Some(shown.into_any_element());
        }
        let blank = text.is_empty();
        let shown = div()
            .id(("property-text", id))
            .flex()
            .items_center()
            .w_full()
            .h(px(ROW))
            .cursor_text()
            .tab_index(0)
            .inner_focus_ring(cx)
            .when(blank, |cell| cell.text_color(theme.colors.text_tertiary))
            .child(div().min_w_0().truncate().child(match blank {
                true => EMPTY.to_owned(),
                false => text.replace('\n', " "),
            }))
            .on_click(edit);
        Some(shown.into_any_element())
    }

    fn linked_text(
        &self,
        id: usize,
        text: &str,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let accent = theme.colors.interactive_accent;
        let mut parts: Vec<AnyElement> = Vec::new();
        let mut at = 0;
        for (index, (range, raw)) in wiki_link_spans(text).enumerate() {
            let plain = |text: &str| div().child(SharedString::from(text.to_owned()));
            if at < range.start {
                parts.push(plain(&text[at..range.start]).into_any_element());
            }
            at = range.end;
            let Some(link) = WikiLink::parse(raw) else {
                parts.push(plain(raw).into_any_element());
                continue;
            };
            let raw = raw.to_owned();
            let label = link.display_name();
            parts.push(
                div()
                    .id(("property-wiki-link", id * 1000 + index))
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .mx(px(2.))
                    .text_color(accent)
                    .cursor_pointer()
                    .child(
                        Icon::new(IconName::WikiLinkFileIcon)
                            .size(theme.scale.icon.sm)
                            .color(theme.colors.text_tertiary),
                    )
                    .child(
                        div()
                            .border_b_1()
                            .border_color(fade(theme.colors.text_tertiary, 45.))
                            .hover(move |style| style.border_color(fade(accent, 72.)))
                            .child(label),
                    )
                    .child(
                        div().ml(px(1.)).opacity(0.58).child(
                            Icon::new(IconName::WikiLinkArrowIcon)
                                .size(theme.scale.text.sm * 0.72)
                                .stroke(1.75),
                        ),
                    )
                    .on_click(cx.listener(move |_, _, _, cx| {
                        let target = raw.trim_start_matches('!');
                        let target = target.trim_start_matches("[[").trim_end_matches("]]");
                        let target = target.split('|').next().unwrap_or(target);
                        cx.emit(PropertiesEvent::OpenLink(target.to_owned()));
                    }))
                    .into_any_element(),
            );
        }
        if at < text.len() {
            parts.push(div().child(text[at..].to_owned()).into_any_element());
        }
        div()
            .flex()
            .flex_wrap()
            .min_w_0()
            .gap(px(2.))
            .children(parts)
    }
}

struct FramedPicker {
    picker: gpui::Entity<DatePicker>,
    _events: gpui::Subscription,
}

impl gpui::Render for FramedPicker {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        FloatingSurface::new().child(self.picker.clone())
    }
}

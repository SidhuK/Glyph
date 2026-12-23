use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, RenderOnce, Window, div, prelude::*, px,
};

use super::{Label, RowPlace, SettingsRow, card_fill};
use crate::{theme::ActiveTheme as _, ui::RevealsFocus as _};

const MUTED_OPACITY: f32 = 0.56;

enum Item {
    Row(Box<SettingsRow>),
    Element(AnyElement),
}

#[derive(IntoElement)]
pub(in crate::settings) struct Section {
    title: Label,
    description: Option<AnyElement>,
    aside: Option<AnyElement>,
    items: Vec<Item>,
    place: RowPlace,
    is_muted: bool,
}

impl Section {
    pub fn new(title: impl Into<Label>) -> Self {
        Self {
            title: title.into(),
            description: None,
            aside: None,
            items: Vec::new(),
            place: RowPlace::default(),
            is_muted: false,
        }
    }

    pub fn description(mut self, description: impl IntoElement) -> Self {
        self.description = Some(description.into_any_element());
        self
    }

    pub fn aside(mut self, aside: impl IntoElement) -> Self {
        self.aside = Some(aside.into_any_element());
        self
    }

    pub fn placed(mut self, place: RowPlace) -> Self {
        self.place = place;
        self
    }

    pub fn muted(mut self, is_muted: bool) -> Self {
        self.is_muted = is_muted;
        self
    }

    pub fn row(mut self, row: SettingsRow) -> Self {
        self.items.push(Item::Row(Box::new(row)));
        self
    }

    pub fn rows(mut self, rows: impl IntoIterator<Item = SettingsRow>) -> Self {
        self.items
            .extend(rows.into_iter().map(Box::new).map(Item::Row));
        self
    }

    pub fn maybe_element(self, element: Option<impl IntoElement>) -> Self {
        match element {
            Some(element) => self.element(element),
            None => self,
        }
    }

    pub fn element(mut self, element: impl IntoElement) -> Self {
        self.items.push(Item::Element(element.into_any_element()));
        self
    }
}

impl RenderOnce for Section {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let fill = card_fill(cx);
        let title = self.title.text();
        let part = |index: usize| ElementId::NamedInteger(title.clone(), index as u64);
        let aside = self.aside.map(|aside| {
            div()
                .reveals_focus(part(self.items.len()), window, cx)
                .child(aside)
        });
        let (outline, marker) = (self.place.outline(cx), self.place.marker());
        let last = self.items.len().saturating_sub(1);
        let items = self.items.into_iter().enumerate();
        let items = items.map(|(index, item)| match item {
            Item::Row(row) if index == last => row.last().into_any_element(),
            Item::Row(row) => row.into_any_element(),
            Item::Element(element) => div()
                .reveals_focus(part(index), window, cx)
                .child(element)
                .into_any_element(),
        });
        let items: Vec<_> = items.collect();
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .relative()
            .flex()
            .flex_col()
            .flex_none()
            .gap(px(6.))
            .when(self.is_muted, |section| section.opacity(MUTED_OPACITY))
            .child(marker)
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap(px(12.))
                    .px(px(4.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .min_w_0()
                            .gap(px(2.))
                            .text_size(theme.scale.text.xs)
                            .child(
                                div()
                                    .line_height(theme.scale.leading(theme.scale.text.xs, 1.35))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors.text_tertiary)
                                    .child(self.title.highlighted(cx)),
                            )
                            .children(self.description.map(|description| {
                                div()
                                    .line_height(theme.scale.leading(theme.scale.text.xs, 1.45))
                                    .text_color(colors.text_secondary)
                                    .child(description)
                            })),
                    )
                    .children(aside.map(|aside| {
                        div()
                            .flex()
                            .flex_none()
                            .h(theme.scale.text.base * 1.35)
                            .items_center()
                            .gap(px(8.))
                            .child(aside)
                    })),
            )
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .w_full()
                    .overflow_hidden()
                    .border_1()
                    .border_color(colors.border_light)
                    .rounded(theme.radius.lg)
                    .bg(if self.place.is_target {
                        colors.bg_hover
                    } else {
                        fill
                    })
                    .children(items)
                    .children(outline),
            )
    }
}

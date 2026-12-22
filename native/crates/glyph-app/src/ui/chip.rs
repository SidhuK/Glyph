use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, SharedString, Window, div,
    prelude::*, px,
};

use super::{Glyph, IconButton, button::ClickHandler};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, ChipColors, TagTone},
};

const TEXT_TO_HEIGHT: f32 = 20. / 14.;

#[derive(IntoElement)]
pub struct Chip {
    id: ElementId,
    label: SharedString,
    parent: Option<SharedString>,
    icon: Option<Glyph>,
    colors: ChipColors,
    on_click: Option<ClickHandler>,
    on_remove: Option<ClickHandler>,
}

impl Chip {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        colors: ChipColors,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            parent: None,
            icon: None,
            colors,
            on_click: None,
            on_remove: None,
        }
    }

    pub fn tag(id: impl Into<ElementId>, tag: &str, cx: &App) -> Self {
        let colors = TagTone::for_name(tag).resolve(cx.theme());
        match tag.rsplit_once('/') {
            Some((parent, name)) => Self {
                parent: Some(format!("{parent}/").into()),
                ..Self::new(id, name.to_owned(), colors)
            },
            None => Self::new(id, tag.to_owned(), colors),
        }
    }

    pub fn icon(mut self, icon: impl Into<Glyph>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }

    pub fn on_remove(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove = Some(Rc::new(handler));
        self
    }
}

impl RenderOnce for Chip {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = self.colors;
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(4.))
            .h(theme.scale.text.base * TEXT_TO_HEIGHT)
            .max_w_full()
            .px(px(6.))
            .rounded(theme.radius.sm)
            .bg(colors.fill)
            .text_color(colors.ink)
            .text_size(theme.scale.text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .children(self.icon.map(|icon| icon.size(theme.scale.icon.xs)))
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .children(
                        self.parent
                            .map(|parent| div().text_color(colors.ink_parent).child(parent)),
                    )
                    .child(div().min_w_0().truncate().child(self.label)),
            )
            .children(self.on_remove.map(|handler| {
                IconButton::new("remove", IconName::Cancel01Icon)
                    .size(px(14.))
                    .icon_size(theme.scale.icon.xs)
                    .color(colors.ink_quiet)
                    .on_click(move |event, window, cx| handler(event, window, cx))
            }))
            .when_some(self.on_click, |chip, handler| {
                chip.hover(move |style| style.bg(colors.fill_hover))
                    .on_click(move |event, window, cx| handler(event, window, cx))
            })
    }
}

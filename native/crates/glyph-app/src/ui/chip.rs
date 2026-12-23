use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, FontWeight, IntoElement, RenderOnce, Role, SharedString, Window,
    div, prelude::*, px,
};

use super::{IconButton, Named as _, button::ClickHandler};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, ChipColors, TagTone},
};

const REMOVABLE: &str = "removable-chip";
const TEXT_TO_HEIGHT: f32 = 20. / 14.;

#[derive(IntoElement)]
pub struct Chip {
    id: ElementId,
    label: SharedString,
    parent: Option<SharedString>,
    name: Option<SharedString>,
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
            name: None,
            colors,
            on_click: None,
            on_remove: None,
        }
    }

    pub fn tag(id: impl Into<ElementId>, tag: &str, cx: &App) -> Self {
        let colors = TagTone::for_name(tag).resolve(cx.theme());
        match tag.rsplit_once('/') {
            Some((parent, name)) => Self {
                parent: Some(parent.to_owned().into()),
                name: Some(tag.to_owned().into()),
                ..Self::new(id, name.to_owned(), colors)
            },
            None => Self::new(id, tag.to_owned(), colors),
        }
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let within =
            window.use_keyed_state((self.id.clone(), "removal"), cx, |_, cx| cx.focus_handle());
        let within = within.read(cx).clone();
        let is_reached = within.contains_focused(window, cx);
        let theme = cx.theme();
        let colors = self.colors;
        let removable = self.on_remove.is_some();
        let role = match self.on_click.is_some() {
            true => Role::Button,
            false => Role::Label,
        };
        div()
            .id(self.id)
            .named(role, self.name.unwrap_or_else(|| self.label.clone()))
            .group(REMOVABLE)
            .flex()
            .flex_none()
            .items_center()
            .h(theme.scale.text.base * TEXT_TO_HEIGHT)
            .max_w_full()
            .px(px(5.))
            .border_1()
            .border_color(colors.edge)
            .rounded(theme.radius.sm)
            .bg(colors.fill)
            .text_color(colors.ink)
            .text_size(theme.scale.text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .children(self.parent.map(|parent| {
                        div()
                            .flex()
                            .min_w_0()
                            .child(div().text_color(colors.ink_parent).child(parent))
                            .child(
                                div()
                                    .px(px(1.))
                                    .text_color(colors.ink_quiet)
                                    .font_weight(FontWeight::NORMAL)
                                    .child("/"),
                            )
                    }))
                    .child(div().min_w_0().truncate().child(self.label)),
            )
            .children(self.on_remove.map(|handler| {
                let remove = IconButton::new("remove", IconName::Cancel01Icon)
                    .size(px(14.))
                    .icon_size(px(10.))
                    .color(colors.ink)
                    .on_click(move |event, window, cx| handler(event, window, cx));
                div()
                    .track_focus(&within)
                    .flex()
                    .flex_none()
                    .justify_end()
                    .w(match is_reached {
                        true => px(17.),
                        false => px(0.),
                    })
                    .overflow_hidden()
                    .group_hover(REMOVABLE, |style| style.w(px(17.)))
                    .child(remove)
            }))
            .when(removable, |chip| {
                chip.hover(move |style| {
                    style
                        .pr(px(2.))
                        .bg(colors.fill_hover)
                        .border_color(colors.edge_hover)
                })
            })
            .when_some(self.on_click, |chip, handler| {
                chip.hover(move |style| style.bg(colors.fill_hover).border_color(colors.edge_hover))
                    .on_click(move |event, window, cx| handler(event, window, cx))
            })
    }
}

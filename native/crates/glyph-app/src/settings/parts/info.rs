use gpui::{
    Anchor, App, ElementId, IntoElement, SharedString, Window, div, prelude::*, px, relative,
};
use gpui_base::Selectable;

use crate::{
    assets::IconName,
    theme::ActiveTheme as _,
    ui::{
        FloatingSurface, FocusRing as _, Hint, Hinted as _, HoverFill, HoverFilled as _, Icon,
        Named as _, popover,
    },
};

const WIDTH: f32 = 360.;

#[derive(IntoElement)]
struct InfoButton {
    label: SharedString,
    open: bool,
}

impl Selectable for InfoButton {
    fn selected(mut self, selected: bool) -> Self {
        self.open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.open
    }
}

impl gpui::RenderOnce for InfoButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id("info-button")
            .flex()
            .flex_none()
            .size(px(20.))
            .items_center()
            .justify_center()
            .rounded(theme.radius.md)
            .text_color(colors.text_tertiary)
            .when(self.open, |button| {
                button.bg(colors.bg_hover).text_color(colors.text_primary)
            })
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .hover(move |style| style.text_color(colors.text_primary))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(Icon::new(IconName::InformationCircleIcon).size(theme.scale.icon.sm))
            .hinted(Hint::new(self.label.clone()))
            .named_button(self.label)
            .aria_expanded(self.open)
    }
}

pub(in crate::settings) fn info_hint(
    id: impl Into<ElementId>,
    label: impl Into<SharedString>,
    text: SharedString,
) -> impl IntoElement {
    let trigger = InfoButton {
        label: label.into(),
        open: false,
    };
    popover(id)
        .anchor(Anchor::TopLeft)
        .trigger(trigger)
        .content(move |_, _, cx| {
            let theme = cx.theme();
            FloatingSurface::new()
                .w(px(WIDTH))
                .px(px(14.))
                .py(px(12.))
                .child(
                    div()
                        .text_size(theme.scale.text.sm)
                        .line_height(relative(1.45))
                        .text_color(theme.colors.text_secondary)
                        .child(text.clone()),
                )
        })
}

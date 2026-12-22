use gpui::{
    App, ClickEvent, ElementId, Hsla, IntoElement, MouseButton, Pixels, RenderOnce, SharedString,
    Window, div, prelude::*, px,
};
use gpui_base::Selectable;

use crate::{
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{Glyph, Hinted as _},
};

type ClickHandler = Box<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(IntoElement)]
pub struct OverlayButton {
    id: ElementId,
    glyph: Glyph,
    glyph_size: Option<Pixels>,
    width: Pixels,
    height: Pixels,
    label: SharedString,
    ink: Option<Hsla>,
    on_click: Option<ClickHandler>,
    selected: bool,
}

impl OverlayButton {
    pub fn new(
        id: impl Into<ElementId>,
        glyph: impl Into<Glyph>,
        label: impl Into<SharedString>,
    ) -> Self {
        Self {
            id: id.into(),
            glyph: glyph.into(),
            glyph_size: None,
            width: px(22.),
            height: px(18.),
            label: label.into(),
            ink: None,
            on_click: None,
            selected: false,
        }
    }

    pub fn sized(mut self, width: Pixels, height: Pixels, glyph: Pixels) -> Self {
        (self.width, self.height) = (width, height);
        self.glyph_size = Some(glyph);
        self
    }

    pub fn ink(mut self, ink: Option<Hsla>) -> Self {
        self.ink = ink;
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Box::new(handler));
        self
    }
}

impl Selectable for OverlayButton {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl RenderOnce for OverlayButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let ink = self.ink.unwrap_or(fade(colors.text_tertiary, 88.));
        let hover = mix(colors.bg_primary, 88., colors.bg_hover);
        let size = self.glyph_size.unwrap_or(theme.scale.icon.sm);
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(self.width)
            .h(self.height)
            .rounded(theme.radius.sm)
            .bg(fade(colors.bg_primary, 72.))
            .text_color(ink)
            .when(self.selected, |button| {
                button.bg(hover).text_color(colors.text_primary)
            })
            .hover(|style| style.bg(hover).text_color(colors.text_primary))
            .cursor_pointer()
            .block_mouse_except_scroll()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .when_some(self.on_click, |button, handler| button.on_click(handler))
            .child(self.glyph.size(size))
            .hinted(self.label)
    }
}

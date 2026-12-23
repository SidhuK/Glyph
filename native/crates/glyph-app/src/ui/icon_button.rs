use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, Hsla, IntoElement, MouseButton, Pixels, RenderOnce, Role,
    SharedString, Window, div, prelude::*, px,
};
use gpui_base::Selectable;

use super::window_drag::WindowDrag as _;
use super::{
    FocusRing as _, Glyph, Hint, Hinted as _, HoverFill, HoverFilled as _, Named as _,
    button::ClickHandler, hovering,
};
use crate::theme::ActiveTheme as _;

const DISABLED_OPACITY: f32 = 0.45;

#[derive(IntoElement)]
pub struct IconButton {
    id: ElementId,
    glyph: Glyph,
    size: Pixels,
    width: Option<Pixels>,
    icon_size: Option<Pixels>,
    color: Option<Hsla>,
    round: bool,
    disabled: bool,
    selected: bool,
    hint: Option<Hint>,
    label: Option<SharedString>,
    toggled: Option<bool>,
    revealer: Option<&'static str>,
    on_click: Option<ClickHandler>,
}

impl IconButton {
    pub fn new(id: impl Into<ElementId>, glyph: impl Into<Glyph>) -> Self {
        Self {
            id: id.into(),
            glyph: glyph.into(),
            size: px(28.),
            width: None,
            icon_size: None,
            color: None,
            round: false,
            disabled: false,
            selected: false,
            hint: None,
            label: None,
            toggled: None,
            revealer: None,
            on_click: None,
        }
    }

    pub fn size(mut self, size: Pixels) -> Self {
        self.size = size;
        self
    }

    pub fn width(mut self, width: Pixels) -> Self {
        self.width = Some(width);
        self
    }

    pub fn icon_size(mut self, size: Pixels) -> Self {
        self.icon_size = Some(size);
        self
    }

    pub fn color(mut self, color: Hsla) -> Self {
        self.color = Some(color);
        self
    }

    pub fn round(mut self) -> Self {
        self.round = true;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn hint(mut self, hint: impl Into<Hint>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn toggled(mut self, is_on: bool) -> Self {
        self.toggled = Some(is_on);
        self
    }

    pub fn revealed_by(mut self, group: &'static str) -> Self {
        self.revealer = Some(group);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(Rc::new(handler));
        self
    }
}

impl Selectable for IconButton {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl RenderOnce for IconButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hover = hovering(self.id.clone(), window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let radius = if self.round {
            self.size
        } else {
            theme.radius.md
        };
        let name = self.id.clone();
        div()
            .id(self.id)
            .debug_selector(move || name.to_string())
            .flex()
            .flex_none()
            .size(self.size)
            .when_some(self.width, |button, width| button.w(width))
            .items_center()
            .justify_center()
            .rounded(radius)
            .text_color(hover.ink(
                self.color.unwrap_or(colors.text_secondary),
                colors.text_primary,
            ))
            .when(self.selected, |button| {
                button.bg(colors.bg_active).text_color(colors.text_primary)
            })
            .when(!self.disabled && !self.selected, |button| {
                let fill = HoverFill::new(colors.bg_hover, radius).pressed(colors.bg_active);
                button.hover_fill(fill).child(hover.marker())
            })
            .child(
                self.glyph
                    .size(self.icon_size.unwrap_or(theme.scale.icon.md)),
            )
            .map(|button| {
                if self.disabled {
                    return button.opacity(DISABLED_OPACITY);
                }
                button
                    .tab_index(0)
                    .revealing_focus_ring(cx)
                    .when_some(self.revealer.filter(|_| !self.selected), |button, group| {
                        button
                            .opacity(0.)
                            .group_hover(group, |style| style.opacity(1.))
                    })
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .when_some(self.on_click, |button, handler| {
                        button
                            .keeps_window_still()
                            .on_click(move |event, window, cx| handler(event, window, cx))
                    })
            })
            .role(Role::Button)
            .when_some(self.hint, |button, hint| button.hinted(hint))
            .when_some(self.label, |button, label| button.aria_label(label))
            .when_some(self.toggled, |button, is_on| button.switched(is_on))
    }
}

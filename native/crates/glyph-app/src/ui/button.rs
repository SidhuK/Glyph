use std::rc::Rc;

use gpui::{
    App, ClickEvent, ElementId, FontWeight, Hsla, IntoElement, MouseButton, RenderOnce,
    SharedString, Window, div, prelude::*, px, rems,
};
use gpui_base::Selectable;

use super::window_drag::WindowDrag as _;
use super::{FocusRing as _, Glyph, Hint, Hinted as _, HoverFill, HoverFilled as _, Named as _};
use crate::theme::{ActiveTheme as _, Theme, color::fade};

const DISABLED_OPACITY: f32 = 0.5;

pub(super) type ClickHandler = Rc<dyn Fn(&ClickEvent, &mut Window, &mut App)>;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonVariant {
    #[default]
    Primary,
    Destructive,
    Outline,
    Secondary,
    Ghost,
    Link,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ButtonSize {
    ExtraSmall,
    Small,
    #[default]
    Medium,
    Large,
}

struct ButtonColors {
    fill: Hsla,
    fill_hover: Hsla,
    text: Hsla,
    border: Hsla,
}

impl ButtonVariant {
    fn colors(self, theme: &Theme) -> ButtonColors {
        let colors = &theme.colors;
        let clear = gpui::transparent_black();
        let (fill, fill_hover, text) = match self {
            Self::Primary => (
                colors.interactive_accent,
                fade(colors.interactive_accent, 90.),
                colors.text_inverse,
            ),
            Self::Destructive => (
                colors.status_danger_fg,
                fade(colors.status_danger_fg, 90.),
                colors.text_inverse,
            ),
            Self::Outline => (colors.bg_primary, colors.bg_hover, colors.text_primary),
            Self::Secondary => (
                colors.bg_secondary,
                fade(colors.bg_secondary, 80.),
                colors.text_primary,
            ),
            Self::Ghost => (clear, colors.bg_hover, colors.text_primary),
            Self::Link => (clear, clear, colors.interactive_accent),
        };
        let border = match self {
            Self::Outline => colors.border_default,
            _ => clear,
        };
        ButtonColors {
            fill,
            fill_hover,
            text,
            border,
        }
    }
}

#[derive(IntoElement)]
pub struct Button {
    id: ElementId,
    label: SharedString,
    icon: Option<Glyph>,
    variant: ButtonVariant,
    size: ButtonSize,
    disabled: bool,
    selected: bool,
    full_width: bool,
    hint: Option<Hint>,
    on_click: Option<ClickHandler>,
}

impl Button {
    pub fn new(id: impl Into<ElementId>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            variant: ButtonVariant::default(),
            size: ButtonSize::default(),
            disabled: false,
            selected: false,
            full_width: false,
            hint: None,
            on_click: None,
        }
    }

    pub fn icon(mut self, icon: impl Into<Glyph>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn variant(mut self, variant: ButtonVariant) -> Self {
        self.variant = variant;
        self
    }

    pub fn size(mut self, size: ButtonSize) -> Self {
        self.size = size;
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }

    pub fn full_width(mut self) -> Self {
        self.full_width = true;
        self
    }

    pub fn hint(mut self, hint: impl Into<Hint>) -> Self {
        self.hint = Some(hint.into());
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

impl Selectable for Button {
    fn selected(mut self, selected: bool) -> Self {
        self.selected = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.selected
    }
}

impl RenderOnce for Button {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = self.variant.colors(theme);
        let (height, padding) = match self.size {
            ButtonSize::ExtraSmall => (1.5, 0.5),
            ButtonSize::Small => (2., 0.75),
            ButtonSize::Medium => (2.25, 1.),
            ButtonSize::Large => (2.5, 1.5),
        };
        let text = match self.size {
            ButtonSize::ExtraSmall => theme.scale.text.xs,
            _ => theme.scale.text.sm,
        };
        let label = self.label.clone();
        let underlined = self.variant == ButtonVariant::Link;
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .h(rems(height))
            .px(rems(padding))
            .when(self.full_width, |button| button.w_full())
            .rounded(theme.radius.md)
            .border_1()
            .border_color(colors.border)
            .bg(if self.selected {
                colors.fill_hover
            } else {
                colors.fill
            })
            .text_color(colors.text)
            .text_size(text)
            .line_height(rems(1.25))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .when(!self.disabled, |button| {
                button.hover_fill(HoverFill::new(colors.fill_hover, theme.radius.md - px(1.)))
            })
            .children(self.icon)
            .child(self.label)
            .map(|button| {
                if self.disabled {
                    return button.opacity(DISABLED_OPACITY);
                }
                button
                    .tab_index(0)
                    .map(|button| match self.variant {
                        ButtonVariant::Ghost | ButtonVariant::Link => button.inner_focus_ring(cx),
                        _ => button.focus_ring(cx),
                    })
                    .when(underlined, |button| button.hover(|style| style.underline()))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .when_some(self.on_click, |button, handler| {
                        button
                            .keeps_window_still()
                            .on_click(move |event, window, cx| handler(event, window, cx))
                    })
            })
            .when_some(self.hint, |button, hint| button.hinted(hint))
            .named_button(label)
    }
}

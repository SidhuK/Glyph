use std::rc::Rc;

use gpui::{
    App, ElementId, IntoElement, MouseButton, RenderOnce, SharedString, Window, div, prelude::*, px,
};

use super::{CONTROL_HEIGHT, pill};
use crate::{
    theme::{ActiveTheme as _, color::fade},
    ui::{FocusRing as _, Glyph, Hint, Hinted as _, HoverFill, HoverFilled as _, Named as _},
};

const DISABLED_OPACITY: f32 = 0.5;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::settings) enum Tone {
    #[default]
    Soft,
    Primary,
    Destructive,
    Ghost,
    Text,
}

type ClickHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(IntoElement)]
pub(in crate::settings) struct SettingsButton {
    id: ElementId,
    label: SharedString,
    icon: Option<Glyph>,
    tone: Tone,
    hint: Option<SharedString>,
    disabled: bool,
    on_click: ClickHandler,
}

impl SettingsButton {
    pub fn new(
        id: impl Into<ElementId>,
        label: impl Into<SharedString>,
        on_click: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            icon: None,
            tone: Tone::default(),
            hint: None,
            disabled: false,
            on_click: Rc::new(on_click),
        }
    }

    pub fn icon(mut self, icon: impl Into<Glyph>) -> Self {
        self.icon = Some(icon.into());
        self
    }

    pub fn tone(mut self, tone: Tone) -> Self {
        self.tone = tone;
        self
    }

    pub fn hint(mut self, hint: SharedString) -> Self {
        self.hint = Some(hint);
        self
    }

    pub fn disabled(mut self, disabled: bool) -> Self {
        self.disabled = disabled;
        self
    }
}

impl RenderOnce for SettingsButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let pill = pill(cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let clear = gpui::transparent_black();
        let (fill, hovered, ink, hovered_ink) = match self.tone {
            Tone::Soft => (
                pill.fill,
                pill.hovered,
                colors.text_primary,
                colors.text_primary,
            ),
            Tone::Primary => (
                colors.interactive_accent,
                colors.interactive_accent_hover,
                colors.text_inverse,
                colors.text_inverse,
            ),
            Tone::Destructive => (
                colors.status_danger_bg,
                fade(colors.status_danger_fg, 18.),
                colors.status_danger_fg,
                colors.status_danger_fg,
            ),
            Tone::Ghost => (clear, pill.fill, colors.text_secondary, colors.text_primary),
            Tone::Text => (clear, clear, colors.text_secondary, colors.text_primary),
        };
        let padding = if self.tone == Tone::Text { 4. } else { 10. };
        let (on_click, hint, name) = (self.on_click, self.hint, self.label.clone());
        div()
            .id(self.id)
            .flex()
            .flex_none()
            .h(px(CONTROL_HEIGHT))
            .px(px(padding))
            .items_center()
            .justify_center()
            .gap(px(8.))
            .rounded(theme.radius.md)
            .bg(fill)
            .text_color(ink)
            .text_size(theme.scale.text.sm)
            .whitespace_nowrap()
            .when(!self.disabled, |button| {
                button.hover_fill(HoverFill::new(hovered, theme.radius.md).resting(Some(fill)))
            })
            .children(self.icon)
            .child(self.label)
            .map(|button| {
                if self.disabled {
                    return button.opacity(DISABLED_OPACITY);
                }
                button
                    .tab_index(0)
                    .map(|button| match self.tone {
                        Tone::Soft | Tone::Primary => button.focus_ring(cx),
                        Tone::Destructive | Tone::Ghost | Tone::Text => button.inner_focus_ring(cx),
                    })
                    .hover(move |style| style.text_color(hovered_ink))
                    .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
                    .on_click(move |_, window, cx| {
                        cx.stop_propagation();
                        on_click(window, cx);
                    })
            })
            .when_some(hint, |button, hint| button.hinted(Hint::new(hint)))
            .named_button(name)
    }
}

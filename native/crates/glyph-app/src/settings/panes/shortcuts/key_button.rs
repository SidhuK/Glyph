use std::rc::Rc;

use glyph_core::shortcuts::{Shortcut, format_shortcut_parts};
use gpui::{
    AnyElement, App, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px,
};

use super::text;
use crate::{
    assets::IconName,
    settings::parts::ROW_GROUP,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, HoverFill, HoverFilled as _, IconButton, Named as _},
};

const HEIGHT: f32 = 26.;
const MIN_WIDTH: f32 = 72.;
const KEY_SIZE: f32 = 18.;
const ACTION_SIZE: f32 = 24.;
const BUTTON_GROUP: &str = "record-shortcut";

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

pub(super) enum KeyButton {
    Resting(Option<Shortcut>),
    Recording(Option<Shortcut>),
}

fn keys(shortcut: &Shortcut, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let parts = format_shortcut_parts(shortcut).into_iter().map(|part| {
        div()
            .flex()
            .min_w(px(KEY_SIZE))
            .h(px(KEY_SIZE))
            .px(px(4.))
            .items_center()
            .justify_center()
            .border_1()
            .border_color(colors.border_default)
            .rounded(theme.radius.sm)
            .text_size(theme.scale.text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .group_hover(BUTTON_GROUP, move |style| {
                style
                    .border_color(colors.border_strong)
                    .text_color(colors.text_secondary)
            })
            .child(part)
    });
    div().flex().gap(px(2.)).children(parts).into_any_element()
}

impl KeyButton {
    fn is_recording(&self) -> bool {
        matches!(self, Self::Recording(_))
    }

    fn face(&self, cx: &App) -> AnyElement {
        match self {
            Self::Recording(Some(draft)) => {
                let held = format_shortcut_parts(draft).concat();
                format!("{held}…").into_any_element()
            }
            Self::Recording(None) => text("pressShortcut").into_any_element(),
            Self::Resting(Some(shortcut)) => keys(shortcut, cx),
            Self::Resting(None) => div()
                .opacity(0.)
                .group_hover(ROW_GROUP, |style| style.opacity(1.))
                .child(text("recordHint"))
                .into_any_element(),
        }
    }
}

#[derive(IntoElement)]
pub(super) struct BindingControls {
    action: SharedString,
    key: KeyButton,
    on_record: Handler,
    on_remove: Option<Handler>,
    on_reset: Option<Handler>,
}

impl BindingControls {
    pub fn new(
        action: SharedString,
        key: KeyButton,
        on_record: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            action,
            key,
            on_record: Rc::new(on_record),
            on_remove: None,
            on_reset: None,
        }
    }

    pub fn on_remove(
        mut self,
        is_shown: bool,
        on_remove: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_remove = is_shown.then(|| Rc::new(on_remove) as Handler);
        self
    }

    pub fn on_reset(
        mut self,
        is_shown: bool,
        on_reset: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_reset = is_shown.then(|| Rc::new(on_reset) as Handler);
        self
    }
}

impl RenderOnce for BindingControls {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let is_recording = self.key.is_recording();
        let face = self.key.face(cx);
        let theme = cx.theme();
        let (colors, icon_size) = (theme.colors, theme.scale.icon.lg);
        let action = |id: &'static str, icon, hint: &str, on_click: Handler| {
            IconButton::new(id, icon)
                .size(px(ACTION_SIZE))
                .icon_size(icon_size)
                .hint(text(hint))
                .on_click(move |_, window, cx| on_click(window, cx))
        };
        let remove = self
            .on_remove
            .map(|remove| action("remove", IconName::Delete02Icon, "removeTitle", remove));
        let reset = self
            .on_reset
            .map(|reset| action("reset", IconName::ReloadIcon, "resetTitle", reset));
        let on_record = self.on_record;
        div()
            .flex()
            .flex_none()
            .items_center()
            .justify_end()
            .gap(px(4.))
            .mr(px(-8.))
            .child(
                div()
                    .flex()
                    .gap(px(2.))
                    .opacity(0.)
                    .group_hover(ROW_GROUP, |style| style.opacity(1.))
                    .children(remove)
                    .children(reset),
            )
            .child(
                div()
                    .id("record")
                    .group(BUTTON_GROUP)
                    .flex()
                    .min_w(px(MIN_WIDTH))
                    .h(px(HEIGHT))
                    .px(px(8.))
                    .items_center()
                    .justify_end()
                    .rounded(theme.radius.md)
                    .text_size(theme.scale.text.sm)
                    .text_color(colors.text_tertiary)
                    .whitespace_nowrap()
                    .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                    .hover(move |style| style.text_color(colors.text_primary))
                    .when(is_recording, |button| {
                        button.bg(colors.bg_active).text_color(colors.text_primary)
                    })
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .named_button(t!(
                        "settings.general:shortcuts.record",
                        action = self.action
                    ))
                    .child(face)
                    .on_click(move |_, window, cx| on_record(window, cx)),
            )
    }
}

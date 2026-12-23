use gpui::{
    App, Context, FocusHandle, Focusable, IntoElement, Render, SharedString, Window, div,
    prelude::*, px,
};

use crate::theme::ActiveTheme as _;

pub struct Unavailable {
    reason: SharedString,
    focus: FocusHandle,
}

impl Unavailable {
    pub fn new(reason: impl Into<SharedString>, cx: &mut Context<Self>) -> Self {
        Self {
            reason: reason.into(),
            focus: cx.focus_handle(),
        }
    }
}

impl Focusable for Unavailable {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for Unavailable {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        div()
            .debug_selector(|| "canvas-unavailable".into())
            .track_focus(&self.focus)
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .p(px(24.))
            .bg(colors.bg_primary)
            .text_color(colors.text_secondary)
            .child(self.reason.clone())
    }
}

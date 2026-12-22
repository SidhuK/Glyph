use gpui::{
    App, Context, ExternalPaths, IntoElement, ParentElement as _, Pixels, Render, Size,
    Styled as _, Window, div, prelude::*,
};

use super::NoteEditor;
use crate::{
    commands::EDITOR_CONTEXT,
    editor::ribbon::ribbon,
    theme::{ActiveTheme as _, Appearance, AppearanceSettings},
};

#[derive(Clone, Debug, PartialEq)]
pub(super) struct LookKey {
    settings: AppearanceSettings,
    appearance: Appearance,
    window: Size<Pixels>,
}

impl LookKey {
    fn now(window: &Window, cx: &App) -> Self {
        let theme = cx.theme();
        Self {
            settings: theme.settings.clone(),
            appearance: theme.appearance,
            window: window.viewport_size(),
        }
    }
}

impl NoteEditor {
    pub(super) fn shows_ribbon(&self, cx: &App) -> bool {
        self.can_format(cx) && self.settings.format_bar && self.options.surface.has_ribbon()
    }
}

impl Render for NoteEditor {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let look = LookKey::now(window, cx);
        if self.look.as_ref() != Some(&look) {
            self.look = Some(look);
            self.apply_look(window, cx);
        }
        let body_color = cx.theme().colors.editor_body_color;
        let bar = self.shows_ribbon(cx).then(|| {
            let format = self.active_format(cx);
            ribbon(&cx.entity(), &format, cx).into_any_element()
        });
        let menu = self.suggestions(window, cx);
        let popup = self.popup(cx);
        div()
            .key_context(EDITOR_CONTEXT)
            .track_focus(&self.focus)
            .relative()
            .flex()
            .flex_col()
            .size_full()
            .min_h_0()
            .text_color(body_color)
            .children(self.notice(cx))
            .children(self.view.clone().map(|view| {
                div()
                    .flex_1()
                    .min_h_0()
                    .capture_any_mouse_down(cx.listener(Self::pressed))
                    .capture_any_mouse_up(cx.listener(Self::released))
                    .on_drop(cx.listener(|note, paths: &ExternalPaths, window, cx| {
                        note.dropped(paths, window, cx);
                    }))
                    .child(view)
            }))
            .children(bar)
            .children(menu)
            .children(popup)
    }
}

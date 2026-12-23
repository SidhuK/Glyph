use gpui::{
    App, Context, ExternalPaths, IntoElement, KeyContext, MouseButton, ParentElement as _, Pixels,
    Render, ScrollEvent, Size, Styled as _, Window, div, prelude::*, px,
};

use super::{NoteEditor, NoteEvent};
use crate::{
    commands::EDITOR_CONTEXT,
    editor::{
        find::{Find, FindAndReplace, FindNext, FindPrevious},
        keys::READING,
        ribbon::ribbon,
    },
    theme::{ActiveTheme as _, Appearance, AppearanceSettings},
};

const FIRST_HEIGHT: Pixels = px(200.);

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
    fn fitted_height(&self, window: &mut Window, cx: &mut Context<Self>) -> Option<Pixels> {
        if !self.options.surface.fits_content() {
            return None;
        }
        let height = self.view.as_ref()?.read(cx).content_height();
        cx.on_next_frame(window, move |note, _, cx| {
            let measured = note
                .view
                .as_ref()
                .and_then(|view| view.read(cx).content_height());
            if measured != height {
                cx.notify();
            }
        });
        Some(height.unwrap_or(FIRST_HEIGHT))
    }

    fn key_context(&self) -> KeyContext {
        let mut context = KeyContext::default();
        context.add(EDITOR_CONTEXT);
        if !self.can_edit() {
            context.add(READING);
        }
        context
    }

    pub(super) fn shows_ribbon(&self, cx: &App) -> bool {
        self.shows_tools(cx) && self.settings.format_bar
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
        let front = self.front_panel(window, cx);
        let find = self.find_bar(window, cx);
        let rollover = self.rollover_button(window, cx);
        let contents = self.contents(window, cx);
        let vim = self.vim_bar(window, cx);
        let menu = self.suggestions(window, cx);
        let popup = self.popup(cx);
        let drag = self.drag_marks(cx);
        let height = self.fitted_height(window, cx);
        let frame = div()
            .key_context(self.key_context())
            .track_focus(&self.focus)
            .relative()
            .flex()
            .flex_col()
            .w_full()
            .when(height.is_none(), |note| note.h_full().min_h_0())
            .text_color(body_color)
            .on_action(cx.listener(|note, _: &Find, window, cx| note.open_find(false, window, cx)))
            .on_action(cx.listener(|note, _: &FindAndReplace, window, cx| {
                note.open_find(true, window, cx);
            }))
            .on_action(cx.listener(|note, _: &FindNext, _, cx| note.step_match(true, cx)))
            .on_action(cx.listener(|note, _: &FindPrevious, _, cx| note.step_match(false, cx)));
        self.vim_keys(frame, cx)
            .children(self.notice(cx))
            .children(self.view.clone().map(|view| {
                self.edit_keys(div(), cx)
                    .relative()
                    .map(|frame| match height {
                        Some(height) => frame.h(height),
                        None => frame.flex_1().min_h_0(),
                    })
                    .id("note-text")
                    .on_mouse_move(cx.listener(Self::pointed))
                    .on_hover(cx.listener(Self::pointer_crossed))
                    .on_scroll(
                        cx.listener(|_, _: &ScrollEvent, _, cx| cx.emit(NoteEvent::Scrolled)),
                    )
                    .capture_any_mouse_down(cx.listener(Self::pressed))
                    .capture_any_mouse_up(cx.listener(Self::released))
                    .on_mouse_up_out(
                        MouseButton::Left,
                        cx.listener(|note, _, _, cx| note.drag_cancelled(cx)),
                    )
                    .capture_key_down(cx.listener(|note, event, _, cx| note.drag_key(event, cx)))
                    .on_drop(cx.listener(|note, paths: &ExternalPaths, window, cx| {
                        note.dropped(paths, window, cx);
                    }))
                    .child(view)
                    .children(front)
            }))
            .children(bar)
            .children(vim)
            .children(rollover)
            .children(contents)
            .children(find)
            .children(menu)
            .children(popup)
            .children(drag)
    }
}

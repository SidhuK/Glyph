use std::ops::Range;

use glyph_core::ai_chat::ContextKind;
use gpui::{Context, SharedString, Window};
use gpui_component::input::InlineTokenError;

use super::{Composer, chips::token_of, draft};
use crate::shell::show_space_error;

impl Composer {
    pub fn attach_files(
        &mut self,
        paths: &[SharedString],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        for path in paths {
            self.attached.attach(ContextKind::File, path);
            self.add_chip(ContextKind::File, path, None, window, cx);
        }
        self.close_panel(window, cx);
    }

    pub(super) fn add_context(
        &mut self,
        kind: ContextKind,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.attached.attach(kind, path);
        let trigger = draft::add_trigger(&self.input.read(cx).content());
        let range = trigger.map(|trigger| trigger.range);
        self.add_chip(kind, path, range, window, cx);
        self.close_panel(window, cx);
        self.focus(window, cx);
    }

    fn add_chip(
        &mut self,
        kind: ContextKind,
        path: &str,
        replaced: Option<Range<usize>>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let token = token_of(kind, path);
        let added = self.input.update(cx, |input, cx| {
            let content = input.content();
            let end = content.text().len();
            let is_known = content
                .tokens()
                .iter()
                .any(|span| span.token().id() == token.id());
            let range = replaced.unwrap_or(end..end);
            input.set_selected_range(range.clone(), cx);
            if is_known {
                if !range.is_empty() {
                    input.replace("", window, cx);
                }
                return Ok(());
            }
            let before = &content.text()[..range.start];
            if !before.is_empty() && !before.ends_with(char::is_whitespace) {
                input.replace(" ", window, cx);
            }
            input.replace_with_token(token, window, cx)?;
            let end = input.value().len();
            input.set_selected_range(end..end, cx);
            input.insert(" ", window, cx);
            Ok::<_, InlineTokenError>(())
        });
        if let Err(error) = added {
            show_space_error(error.to_string(), window, cx);
        }
        self.follow_text(window, cx);
    }

    pub(super) fn remove_context(
        &mut self,
        id: &SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.input.update(cx, |input, cx| {
            let content = input.content();
            if let Some(range) = draft::chip_with_space(&content, id) {
                input.set_selected_range(range, cx);
                input.replace("", window, cx);
            }
        });
        self.follow_text(window, cx);
        self.focus(window, cx);
    }
}

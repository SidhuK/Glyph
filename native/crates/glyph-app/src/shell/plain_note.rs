use glyph_core::{api::space_read_text, rel_path::is_markdown_path};
use gpui::{Context, IntoElement, Render, SharedString, Subscription, Window, div, prelude::*, px};

use super::{NavigationEvent, ShellContext, SpaceEvent, register_file_view};
use crate::theme::ActiveTheme as _;

pub fn register_plain_notes(cx: &mut gpui::App) {
    register_file_view(is_markdown_path, cx, |context, path, _, cx| {
        let context = context.clone();
        cx.new(|cx| PlainNote::new(context, path, cx))
    });
}

struct PlainNote {
    context: ShellContext,
    path: SharedString,
    lines: Result<Vec<SharedString>, SharedString>,
    _changes: [Subscription; 2],
}

impl PlainNote {
    fn new(context: ShellContext, path: SharedString, cx: &mut Context<Self>) -> Self {
        let changes = [
            cx.subscribe(&context.changes, |note, _, event, cx| {
                if matches!(event, SpaceEvent::Changed(refresh) if refresh.is_stale(&note.path)) {
                    note.load(cx);
                }
            }),
            cx.subscribe(&context.navigation, |note, _, event, _| {
                if let NavigationEvent::Renamed { from, to } = event
                    && *from == note.path
                {
                    note.path = to.clone();
                }
            }),
        ];
        let note = Self {
            context,
            path,
            lines: Ok(Vec::new()),
            _changes: changes,
        };
        note.load(cx);
        note
    }

    fn load(&self, cx: &mut Context<Self>) {
        let path = self.path.to_string();
        let text = self
            .context
            .run(cx, move |core, window| space_read_text(core, window, path));
        cx.spawn(async move |note, cx| {
            let loaded = text.await;
            note.update(cx, |note, cx| {
                note.lines = loaded
                    .map(|doc| {
                        doc.text
                            .lines()
                            .map(|line| line.to_owned().into())
                            .collect()
                    })
                    .map_err(Into::into);
                cx.notify();
            })
        })
        .detach();
    }
}

impl Render for PlainNote {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let text = div()
            .id("plain-note")
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .px(px(48.))
            .py(px(16.));
        match &self.lines {
            Ok(lines) => text.children(
                lines
                    .iter()
                    .map(|line| div().min_h(theme.scale.text.md).child(line.clone())),
            ),
            Err(error) => text
                .text_color(theme.colors.text_error)
                .child(error.clone()),
        }
    }
}

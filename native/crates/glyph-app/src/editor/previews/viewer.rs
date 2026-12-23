use std::sync::Arc;

use gpui::{AnyView, App, AppContext as _, SharedString, Window, div, prelude::*, px};

use super::{Canvas, PreviewKind, live::live_view, page::page_markdown};
use crate::{
    editor::{
        EditorMode, EditorOptions, NoteEditor, NoteSpace, Surface,
        host::{HostResult, TextHost},
    },
    theme::ActiveTheme as _,
    ui::{DialogSpec, report_error},
};

const WIDEST: f32 = 1000.;
const TALLEST: f32 = 780.;
const MARGIN: f32 = 32.;
const PADDING: f32 = 12.;

fn page(
    source: &str,
    space: Option<NoteSpace>,
    window: &mut Window,
    cx: &mut App,
) -> HostResult<AnyView> {
    let host = Arc::new(TextHost {
        path: "preview.md".into(),
        text: page_markdown(source)?.into(),
        space,
    });
    let options = EditorOptions {
        surface: Surface::Inline,
        mode: EditorMode::Preview,
        read_only: true,
        ..EditorOptions::default()
    };
    Ok(cx
        .new(|cx| NoteEditor::new(host, options, window, cx))
        .into())
}

pub fn open_viewer(
    kind: PreviewKind,
    source: SharedString,
    space: Option<NoteSpace>,
    window: &mut Window,
    cx: &mut App,
) {
    let theme = cx.theme().clone();
    let view = match kind {
        PreviewKind::Html => match live_view(source.clone(), window, cx) {
            Some(view) => Ok(view),
            None => page(&source, space, window, cx),
        },
        _ => Ok(cx.new(|cx| Canvas::new(kind, source, &theme, cx)).into()),
    };
    let view = match view {
        Ok(view) => view,
        Err(error) => return report_error(kind.edit_label(), &error, window, cx),
    };
    let room = window.viewport_size();
    let width = (f32::from(room.width) - MARGIN).min(WIDEST);
    let height = (f32::from(room.height) - MARGIN).min(TALLEST) - PADDING * 2.;
    DialogSpec::untitled()
        .width(px(width))
        .bare(px(PADDING))
        .body(move |_, cx| {
            let theme = cx.theme();
            let colors = theme.colors;
            div()
                .id("viewer")
                .w_full()
                .h(px(height))
                .when(kind == PreviewKind::Html, |page| page.p(px(PADDING)))
                .overflow_y_scroll()
                .rounded(theme.radius.lg)
                .border_1()
                .border_color(colors.border_default)
                .bg(colors.bg_inset)
                .child(view.clone())
        })
        .open(window, cx);
}

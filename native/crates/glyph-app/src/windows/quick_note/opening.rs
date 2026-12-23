use glyph_core::api::interface_state_load;
use gpui::{App, AppContext as _, Entity, WindowBounds};

use super::{
    QuickNote,
    frame::{FIRST_SIZE, FRAME_KEY, Frame, SMALLEST, first_bounds},
};
use crate::{
    app::core,
    platform::{Backdrop, float_window, window_options},
    windows::{OpeningWindow, WindowRole, follow_backdrop, hide, open::reveal, open_window},
};

pub fn show(cx: &mut App) {
    cx.defer(|cx| {
        let opening = open(cx);
        cx.spawn(async move |cx| {
            let Some(window) = opening.await else {
                return;
            };
            let shown = window.update(cx, |root, window, cx| {
                if let Some(note) = note_in(&root, cx) {
                    note.update(cx, |note, cx| note.shown(window, cx));
                }
                reveal(window, cx);
            });
            if let Err(error) = shown {
                tracing::warn!(%error, "the quick note closed while it was shown");
            }
        })
        .detach();
    });
}

pub(super) fn note_in(root: &gpui::AnyView, cx: &App) -> Option<Entity<QuickNote>> {
    let root = root.clone().downcast::<gpui_base::Root>().ok()?;
    root.read(cx).view().clone().downcast().ok()
}

fn open(cx: &mut App) -> OpeningWindow {
    let state = interface_state_load(core(cx)).unwrap_or_else(|error| {
        tracing::error!(%error, "the quick note forgot its place");
        Default::default()
    });
    let saved = state.window_frames.get(FRAME_KEY).copied();
    let (bounds, display) = first_bounds(saved.as_ref(), cx);
    let mut options = window_options(
        "Quick Note",
        (FIRST_SIZE, SMALLEST),
        Backdrop::FloatingCard.appearance(),
        cx,
    );
    options.window_bounds = Some(WindowBounds::Windowed(bounds));
    options.display_id = display;
    if let Some(titlebar) = &mut options.titlebar {
        titlebar.traffic_light_position = None;
    }
    open_window(WindowRole::QuickNote, options, cx, move |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            hide(window, cx);
            false
        });
        if let Err(error) = float_window(window) {
            tracing::warn!(%error, "the quick note does not stay above other windows");
        }
        follow_backdrop(window, cx);
        cx.new(|cx| QuickNote::new(Frame::new(saved.as_ref()), window, cx))
    })
}

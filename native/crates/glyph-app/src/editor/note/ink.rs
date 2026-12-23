use std::time::Instant;

use gpui::{Context, Window};

use super::NoteEditor;

impl NoteEditor {
    pub fn ink_task(
        &mut self,
        before: usize,
        closes: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if cx.reduce_motion() {
            return;
        }
        let Some(presenter) = &self.presenter else {
            return;
        };
        if presenter.begin_ink(before, closes, Instant::now()) {
            Self::dry_ink(window, cx);
        }
    }

    fn dry_ink(window: &mut Window, cx: &mut Context<Self>) {
        cx.on_next_frame(window, |note, window, cx| {
            let (Some(presenter), Some(view)) = (&note.presenter, &note.view) else {
                return;
            };
            let is_wet = presenter.step_inks(Instant::now());
            view.update(cx, |_, cx| cx.notify());
            if is_wet {
                Self::dry_ink(window, cx);
            }
        });
    }
}

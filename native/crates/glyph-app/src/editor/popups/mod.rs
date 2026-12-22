mod formula;
mod formula_edit;
mod options;
mod task_field;

use gpui::{
    AnyElement, AnyView, App, Context, FocusHandle, IntoElement, Subscription, Window, deferred,
    div, prelude::*, px,
};
use gpui_base::{Align, Placement, Positioner};

use super::NoteEditor;
pub use formula::{Formula, formulas_on};

const OFFSET: f32 = 6.;
const MARGIN: f32 = 8.;
const PRIORITY: usize = 3;

pub struct Popup {
    view: AnyView,
    focus: FocusHandle,
    at: std::ops::Range<usize>,
    _events: Vec<Subscription>,
}

impl NoteEditor {
    fn show_popup(&mut self, popup: Popup, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&popup.focus, cx);
        self.popup = Some(popup);
        cx.notify();
    }

    pub(super) fn close_popup(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.popup.take().is_some() {
            self.focus_text(window, cx);
            cx.notify();
        }
    }

    pub(super) fn popup(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let popup = self.popup.as_ref()?;
        let view: &App = cx;
        let bounds = self.view.as_ref()?.read(view).bounds_of(popup.at.clone())?;
        let positioned = Positioner::side(bounds)
            .placement(Placement::Bottom)
            .align(Align::Start)
            .offset(px(OFFSET))
            .margin(px(MARGIN))
            .child(
                div()
                    .on_mouse_down_out(cx.listener(|note, _, _, cx| {
                        note.popup = None;
                        cx.notify();
                    }))
                    .on_key_down(cx.listener(|note, event: &gpui::KeyDownEvent, window, cx| {
                        if event.keystroke.key == "escape" {
                            cx.stop_propagation();
                            note.close_popup(window, cx);
                        }
                    }))
                    .child(popup.view.clone()),
            );
        Some(
            deferred(positioned)
                .with_priority(PRIORITY)
                .into_any_element(),
        )
    }
}

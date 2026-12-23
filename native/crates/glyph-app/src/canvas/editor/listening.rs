use gpui::{App, Context};

use super::{
    document::{Canvas, CanvasEvent, CanvasState},
    messages::{HostMessage, LoadProblem, PageMessage},
    surface::SurfaceEvent,
};
use crate::{app::update_interface_state, t};

impl Canvas {
    pub(super) fn hear(&mut self, event: SurfaceEvent, cx: &mut Context<Self>) {
        let SurfaceEvent::Said(message) = event else {
            self.is_ready = false;
            self.has_stopped = true;
            self.stop_waiting();
            self.drop_edits(cx);
            return self.fail(t!("canvas.stopped"), cx);
        };
        match message {
            PageMessage::Ready => {
                self.is_ready = true;
                self.follow_app(cx);
                self.surface.send(&HostMessage::Active {
                    active: self.is_active,
                });
                self.load();
                cx.notify();
            }
            PageMessage::Loaded { revision } if revision == self.revision => {
                self.state = CanvasState::Shown;
                cx.notify();
            }
            PageMessage::LoadFailed {
                revision,
                reason,
                message,
            } if revision == self.revision => match reason {
                LoadProblem::AgentCanvas => self.fail(t!("canvas.invalidAgentCanvas"), cx),
                LoadProblem::Document => self.fail(message, cx),
            },
            PageMessage::Loaded { .. } | PageMessage::LoadFailed { .. } => {}
            PageMessage::Changed => self.changed(cx),
            PageMessage::Drawn => self.remember_hint(cx),
            PageMessage::Typing { typing } => {
                self.is_typing = typing;
                cx.notify();
            }
            PageMessage::Text { id, text } => self.answered(id, text),
            PageMessage::OpenNote { path } => cx.emit(CanvasEvent::OpenNote(path.into())),
            PageMessage::OpenLink { address } => open_outside(&address, cx),
            PageMessage::Export { name, data } => cx.emit(CanvasEvent::Export { name, data }),
            PageMessage::Failed { message } => tracing::error!(%message, "canvas page"),
        }
    }

    fn remember_hint(&mut self, cx: &App) {
        self.hint_seen = true;
        let space = self.context.space.to_string();
        update_interface_state(cx, move |state| state.hide_canvas_hint(&space));
    }
}

fn open_outside(address: &str, cx: &App) {
    let scheme = url::Url::parse(address).map(|address| address.scheme().to_owned());
    match scheme.as_deref() {
        Ok("http" | "https" | "mailto") => cx.open_url(address),
        _ => tracing::warn!("a canvas link has an address that cannot be opened"),
    }
}

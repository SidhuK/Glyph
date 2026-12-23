use std::rc::Rc;

use futures::StreamExt as _;
use glyph_core::api::{interface_state_load, space_read_text};
use gpui::{App, Context, EventEmitter, Pixels, Point, SharedString, Subscription, Task};

use super::{
    look::{look_of, page_language},
    messages::{HostMessage, LoadProblem, Look, PageMessage},
    reading::Reads,
    saving::{Disk, Saving},
    surface::{Surface, SurfaceEvent},
};
use crate::{
    app::{SaveRegistration, update_interface_state},
    i18n::current_language,
    shell::{NavigationEvent, ShellContext, SpaceEvent},
    t,
    theme::ActiveTheme as _,
};

const LARGEST_FILE: u64 = 200 * 1024 * 1024;

pub enum CanvasState {
    Loading,
    Shown,
    Failed(SharedString),
}

pub enum CanvasEvent {
    OpenNote(SharedString),
    Export { name: String, data: String },
}

pub struct Canvas {
    pub(super) context: ShellContext,
    pub(super) path: SharedString,
    pub(super) surface: Rc<dyn Surface>,
    pub(super) state: CanvasState,
    pub(super) disk: Option<Disk>,
    pub(super) saving: Saving,
    pub(super) reads: Reads,
    is_ready: bool,
    has_stopped: bool,
    is_typing: bool,
    is_active: bool,
    hint_seen: bool,
    revision: u32,
    look: Option<Look>,
    language: Option<&'static str>,
    loading: Option<Task<()>>,
    _events: Task<()>,
    _saves: SaveRegistration,
    _subscriptions: [Subscription; 2],
}

impl EventEmitter<CanvasEvent> for Canvas {}

struct Found {
    disk: Disk,
    hint_seen: bool,
}

impl Canvas {
    pub fn new(
        context: ShellContext,
        path: SharedString,
        surface: Rc<dyn Surface>,
        mut events: futures::channel::mpsc::UnboundedReceiver<SurfaceEvent>,
        cx: &mut Context<Self>,
    ) -> Self {
        let canvas = cx.entity().downgrade();
        let saves = context.saves.register(move |cx| {
            canvas
                .update(cx, |canvas, cx| canvas.flush(cx))
                .unwrap_or_else(|_| Task::ready(Ok(())))
        });
        let subscriptions = [
            cx.subscribe(&context.navigation, |canvas, _, event, cx| match event {
                NavigationEvent::Renamed { from, to } if *from == canvas.path => {
                    canvas.moved(to.clone(), cx);
                }
                _ => {}
            }),
            cx.subscribe(&context.changes, |canvas, _, event, cx| {
                if let SpaceEvent::Changed(refresh) = event
                    && refresh.is_stale(&canvas.path)
                {
                    canvas.check_disk(cx);
                }
            }),
        ];
        let listening = cx.spawn(async move |this, cx| {
            while let Some(event) = events.next().await {
                if this
                    .update(cx, |canvas, cx| canvas.hear(event, cx))
                    .is_err()
                {
                    return;
                }
            }
        });
        let mut canvas = Self {
            context,
            path,
            surface,
            state: CanvasState::Loading,
            disk: None,
            saving: Saving::default(),
            reads: Reads::default(),
            is_ready: false,
            has_stopped: false,
            is_typing: false,
            is_active: false,
            hint_seen: false,
            revision: 0,
            look: None,
            language: None,
            loading: None,
            _events: listening,
            _saves: saves,
            _subscriptions: subscriptions,
        };
        canvas.check_disk(cx);
        canvas
    }

    pub fn is_drawable(&self) -> bool {
        self.is_ready && !matches!(self.state, CanvasState::Failed(_))
    }

    pub fn is_typing(&self) -> bool {
        self.is_typing
    }

    pub(super) fn check_disk(&mut self, cx: &mut Context<Self>) {
        let (file, path) = (self.context.absolute(&self.path), self.path.to_string());
        let space = self.context.space.clone();
        let read = self.context.run(cx, move |core, window| {
            let size = std::fs::metadata(file).map_err(|error| error.to_string())?;
            if size.len() > LARGEST_FILE {
                return Err(t!("canvas.tooLarge").to_string());
            }
            let document = space_read_text(core, window, path)?;
            let seen = interface_state_load(core)
                .inspect_err(|error| tracing::warn!(%error, "could not read the interface state"))
                .is_ok_and(|state| {
                    state
                        .canvas_hint_seen_spaces
                        .iter()
                        .any(|seen| *seen == space)
                });
            Ok(Found {
                disk: Disk {
                    text: document.text.into(),
                    etag: document.etag,
                    mtime_ms: document.mtime_ms,
                },
                hint_seen: seen,
            })
        });
        self.loading = Some(cx.spawn(async move |this, cx| {
            let found = read.await;
            this.update(cx, |canvas, cx| canvas.found(found, cx)).ok();
        }));
    }

    fn found(&mut self, found: Result<Found, String>, cx: &mut Context<Self>) {
        self.loading = None;
        let found = match found {
            Ok(found) => found,
            Err(error) if self.disk.is_none() => return self.fail(error, cx),
            Err(error) => {
                return tracing::warn!(%error, "the canvas could not be read again");
            }
        };
        let is_same = self
            .disk
            .as_ref()
            .is_some_and(|disk| disk.etag == found.disk.etag);
        if is_same || self.has_stopped || !self.saving.allows_reload() {
            return;
        }
        self.drop_edits(cx);
        self.disk = Some(found.disk);
        self.hint_seen |= found.hint_seen;
        self.revision += 1;
        self.state = CanvasState::Loading;
        self.load();
        cx.notify();
    }

    fn load(&self) {
        if !self.is_ready {
            return;
        }
        let Some(disk) = &self.disk else {
            return;
        };
        self.surface.send(&HostMessage::Load {
            revision: self.revision,
            text: disk.text.to_string(),
            name: self.path.to_string(),
            hint_seen: self.hint_seen,
        });
    }

    fn fail(&mut self, message: impl std::fmt::Display, cx: &mut Context<Self>) {
        self.state = CanvasState::Failed(t!("canvas.loadError", message = message));
        cx.notify();
    }

    fn hear(&mut self, event: SurfaceEvent, cx: &mut Context<Self>) {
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

    pub fn follow_app(&mut self, cx: &App) {
        if !self.is_ready {
            return;
        }
        let look = look_of(cx.theme());
        if self.look.as_ref() != Some(&look) {
            self.surface.send(&HostMessage::Look { look: look.clone() });
            self.look = Some(look);
        }
        let language = page_language(current_language());
        if self.language != Some(language) {
            self.surface.send(&HostMessage::Language {
                code: language.to_owned(),
            });
            self.language = Some(language);
        }
    }

    pub fn set_active(&mut self, active: bool) {
        if self.is_active == active {
            return;
        }
        self.is_active = active;
        if self.is_ready {
            self.surface.send(&HostMessage::Active { active });
        }
    }

    pub fn drop_note(&self, path: &str, place: Point<Pixels>) {
        if matches!(self.state, CanvasState::Shown) {
            self.surface.send(&HostMessage::DropNote {
                path: path.to_owned(),
                x: place.x.into(),
                y: place.y.into(),
            });
        }
    }
}

fn open_outside(address: &str, cx: &App) {
    let scheme = url::Url::parse(address).map(|address| address.scheme().to_owned());
    match scheme.as_deref() {
        Ok("http" | "https" | "mailto") => cx.open_url(address),
        _ => tracing::warn!("a canvas link has an address that cannot be opened"),
    }
}

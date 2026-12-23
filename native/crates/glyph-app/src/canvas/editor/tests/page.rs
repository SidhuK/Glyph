use std::{
    cell::{Cell, RefCell},
    rc::Rc,
    time::Duration,
};

use glyph_core::{api::setting_write, settings::app_settings};
use gpui::{
    AnyElement, App, FocusHandle, InteractiveElement as _, IntoElement as _, Styled as _,
    TestAppContext, div,
};

use crate::{
    app::testing::TestApp,
    canvas::editor::{
        messages::{HostMessage, PageMessage},
        surface::{Surface, SurfaceEvent, SurfaceEvents, TestSurfaces},
    },
    shell::testing::OpenedSpace,
};

pub const PATH: &str = "Plans/Sketch.excalidraw";
pub const EMPTY: &str = "{\"type\":\"excalidraw\",\"elements\":[]}";
const LONGER_THAN_THE_SAVE_DELAY: Duration = Duration::from_millis(600);

struct Drawing {
    events: SurfaceEvents,
    focus: FocusHandle,
    text: RefCell<Option<String>>,
    said: RefCell<Vec<HostMessage>>,
    is_silent: Cell<bool>,
}

#[derive(Clone)]
pub struct FakePage(Rc<Drawing>);

impl FakePage {
    pub fn say(&self, message: PageMessage) {
        self.0
            .events
            .unbounded_send(SurfaceEvent::Said(message))
            .unwrap();
    }

    pub fn stop(&self) {
        self.0.events.unbounded_send(SurfaceEvent::Stopped).unwrap();
    }

    pub fn draw(&self, text: &str) {
        self.0.text.replace(Some(text.to_owned()));
        self.say(PageMessage::Changed);
    }

    pub fn go_silent(&self) {
        self.0.is_silent.set(true);
    }

    pub fn heard(&self) -> Vec<HostMessage> {
        self.0.said.borrow().clone()
    }

    pub fn loads(&self) -> Vec<(u32, String)> {
        let heard = self.heard().into_iter();
        heard
            .filter_map(|message| match message {
                HostMessage::Load { revision, text, .. } => Some((revision, text)),
                _ => None,
            })
            .collect()
    }
}

impl Surface for FakePage {
    fn send(&self, message: &HostMessage) {
        self.0.said.borrow_mut().push(message.clone());
        if self.0.is_silent.get() {
            return;
        }
        match message {
            HostMessage::Load { revision, text, .. } => {
                self.0.text.replace(Some(text.clone()));
                self.say(PageMessage::Loaded {
                    revision: *revision,
                });
                self.say(PageMessage::Changed);
            }
            HostMessage::Read { id } => self.say(PageMessage::Text {
                id: *id,
                text: self.0.text.borrow().clone(),
            }),
            _ => {}
        }
    }

    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.0.focus.clone()
    }

    fn element(&self) -> AnyElement {
        div()
            .debug_selector(|| "canvas-page".into())
            .track_focus(&self.0.focus)
            .size_full()
            .into_any_element()
    }
}

pub struct Drawn<'a> {
    pub space: OpenedSpace<'a>,
    pages: Rc<RefCell<Vec<FakePage>>>,
}

impl<'a> Drawn<'a> {
    pub fn open(text: &str, cx: &'a mut TestAppContext) -> Self {
        let mut drawn = Self::prepared(text, cx);
        drawn.page().say(PageMessage::Ready);
        drawn.settle();
        drawn
    }

    pub fn prepared(text: &str, cx: &'a mut TestAppContext) -> Self {
        let show_folders = |app: &TestApp| {
            setting_write(&app.core, &app_settings::FOLIO_MODE, &false).unwrap();
        };
        let files = [(PATH, text), ("Trip.md", "# Trip")];
        let space = OpenedSpace::prepared(&files, show_folders, cx);
        let pages = Rc::new(RefCell::new(Vec::new()));
        let made = pages.clone();
        let make = move |events: SurfaceEvents, cx: &mut App| {
            let page = FakePage(Rc::new(Drawing {
                events,
                focus: cx.focus_handle(),
                text: RefCell::default(),
                said: RefCell::default(),
                is_silent: Cell::new(false),
            }));
            made.borrow_mut().push(page.clone());
            Rc::new(page) as Rc<dyn Surface>
        };
        let context = space.context.clone();
        space.cx.update(|_, cx| {
            cx.set_global(TestSurfaces(Rc::new(make)));
            context.open_file(PATH, cx);
        });
        space.cx.run_until_parked();
        Self { space, pages }
    }

    pub fn page(&self) -> FakePage {
        self.pages.borrow().last().unwrap().clone()
    }

    pub fn settle(&mut self) {
        for _ in 0..3 {
            self.space.cx.run_until_parked();
            let executor = self.space.cx.executor();
            executor.advance_clock(LONGER_THAN_THE_SAVE_DELAY);
        }
        self.space.cx.run_until_parked();
    }

    pub fn is_dirty(&mut self, path: &str) -> bool {
        let navigation = self.space.context.navigation.clone();
        let read = |cx: &App| navigation.read(cx).tabs().is_dirty(path);
        self.space.cx.read(read)
    }
}

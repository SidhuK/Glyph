use gpui::{
    App, AppContext as _, AsyncWindowContext, Context, Entity, FocusHandle, Focusable, IntoElement,
    Render, SharedString, Subscription, Task, Window, div, prelude::*, px,
};

use glyph_core::api::{etag_for, space_read_pdf};

use super::{
    engine::{Opened, open},
    reader::{Place, Reader, ReaderEvent, rescue},
};
use crate::{
    app::SaveRegistration,
    shell::{NavigationEvent, ShellContext, SpaceEvent},
    t,
    theme::ActiveTheme as _,
};

const LARGEST_FILE: u64 = 1 << 30;

enum State {
    Loading,
    Failed(SharedString),
    Open(Entity<Reader>),
}

pub struct PdfFile {
    context: ShellContext,
    path: SharedString,
    state: State,
    focus: FocusHandle,
    loading: Option<Task<()>>,
    checking: Option<Task<()>>,
    reader_events: Vec<Subscription>,
    _saves: SaveRegistration,
    _subscriptions: [Subscription; 2],
}

fn read(
    context: &ShellContext,
    path: &SharedString,
    cx: &App,
) -> Task<Result<(Vec<u8>, String), String>> {
    let (file, path) = (context.absolute(path), path.to_string());
    context.run(cx, move |core, window| {
        let size = std::fs::metadata(file).map_err(|error| error.to_string())?;
        if size.len() > LARGEST_FILE {
            return Err(t!("pdf.tooLarge").to_string());
        }
        let bytes = space_read_pdf(core, window, path)?;
        let etag = etag_for(&bytes);
        Ok((bytes, etag))
    })
}

impl PdfFile {
    pub fn new(
        context: ShellContext,
        path: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let (file, unsaved) = (cx.weak_entity(), cx.weak_entity());
        let saves = context.saves.register_file(
            move |cx| {
                file.update(cx, |file, cx| file.flush(cx))
                    .unwrap_or_else(|_| Task::ready(Ok(())))
            },
            move |cx| match &unsaved.upgrade()?.read(cx).state {
                State::Open(reader) => rescue(reader, cx),
                _ => None,
            },
        );
        let subscriptions = [
            cx.subscribe(&context.navigation, |file, _, event, cx| match event {
                NavigationEvent::Renamed { from, to } if *from == file.path => {
                    file.renamed(to.clone(), cx);
                }
                NavigationEvent::PageRequested(path) if *path == file.path => {
                    file.go_to_page(cx);
                }
                _ => {}
            }),
            cx.subscribe_in(&context.changes, window, |file, _, event, window, cx| {
                if let SpaceEvent::Changed(refresh) = event
                    && refresh.is_stale(&file.path)
                {
                    file.check_disk(window, cx);
                }
            }),
        ];
        let mut file = Self {
            context,
            path,
            state: State::Loading,
            focus: cx.focus_handle(),
            loading: None,
            checking: None,
            reader_events: Vec::new(),
            _saves: saves,
            _subscriptions: subscriptions,
        };
        file.load(None, window, cx);
        file
    }

    fn load(&mut self, place: Option<Place>, window: &mut Window, cx: &mut Context<Self>) {
        let read = read(&self.context, &self.path, cx);
        self.loading = Some(cx.spawn_in(window, async move |this, cx| {
            let opened = match read.await {
                Ok((bytes, etag)) => open(bytes).await.map(|opened| (opened, etag)),
                Err(error) => Err(error),
            };
            show(this, opened, place, cx);
        }));
    }

    fn opened(
        &mut self,
        opened: Result<(Opened, String), String>,
        place: Option<Place>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.loading = None;
        self.reader_events.clear();
        self.state = match opened {
            Ok((opened, etag)) => {
                let (context, path) = (self.context.clone(), self.path.clone());
                let had_focus = self.focus_handle(cx).contains_focused(window, cx);
                let reader = cx.new(|cx| Reader::new(context, path, opened, etag, place, cx));
                self.reader_events = vec![cx.subscribe_in(
                    &reader,
                    window,
                    |file, _, event: &ReaderEvent, window, cx| match event {
                        ReaderEvent::Settled => file.check_disk(window, cx),
                    },
                )];
                if had_focus {
                    window.focus(&reader.focus_handle(cx), cx);
                }
                #[cfg(test)]
                cx.set_global(super::reader::testing::OpenReader(reader.downgrade()));
                State::Open(reader)
            }
            Err(error) => State::Failed(t!("pdf.loadError", message = error)),
        };
        self.go_to_page(cx);
        cx.notify();
    }

    fn check_disk(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let State::Open(reader) = &self.state else {
            if self.loading.is_none() {
                self.load(None, window, cx);
            }
            return;
        };
        if !reader.read(cx).is_settled() {
            return;
        }
        let read = read(&self.context, &self.path, cx);
        let reader = reader.downgrade();
        self.checking = Some(cx.spawn_in(window, async move |this, cx| {
            let found = match read.await {
                Ok(found) => found,
                Err(error) => return tracing::warn!(%error, "the PDF could not be read again"),
            };
            let place = reader.read_with(cx, |reader, _| {
                let is_new = reader.is_settled() && reader.etag() != found.1;
                is_new.then(|| reader.place())
            });
            let Ok(Some(place)) = place else { return };
            let opened = open(found.0).await.map(|opened| (opened, found.1));
            let settled = reader.read_with(cx, |reader, _| reader.is_settled());
            if settled.unwrap_or(false) {
                show(this, opened, Some(place), cx);
            }
        }));
    }

    fn renamed(&mut self, path: SharedString, cx: &mut Context<Self>) {
        self.path = path.clone();
        if let State::Open(reader) = &self.state {
            reader.update(cx, |reader, cx| reader.moved(path, cx));
        }
    }

    fn go_to_page(&mut self, cx: &mut Context<Self>) {
        let State::Open(reader) = &self.state else {
            return;
        };
        let path = self.path.clone();
        let navigation = &self.context.navigation;
        let jump = navigation.update(cx, |navigation, _| navigation.take_page(&path));
        if let Some(jump) = jump {
            reader.update(cx, |reader, cx| {
                reader.show_page((jump.page as usize).saturating_sub(1), cx);
            });
        }
    }

    fn flush(&mut self, cx: &mut Context<Self>) -> Task<Result<(), String>> {
        match &self.state {
            State::Open(reader) => reader.update(cx, |reader, cx| reader.flush(cx)),
            _ => Task::ready(Ok(())),
        }
    }
}

fn show(
    file: gpui::WeakEntity<PdfFile>,
    opened: Result<(Opened, String), String>,
    place: Option<Place>,
    cx: &mut AsyncWindowContext,
) {
    file.update_in(cx, |file, window, cx| {
        file.opened(opened, place, window, cx)
    })
    .ok();
}

impl Focusable for PdfFile {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        match &self.state {
            State::Open(reader) => reader.focus_handle(cx),
            _ => self.focus.clone(),
        }
    }
}

impl Render for PdfFile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = &cx.theme().colors;
        let root = div()
            .size_full()
            .bg(colors.bg_canvas)
            .track_focus(&self.focus);
        match &self.state {
            State::Loading => root,
            State::Failed(message) => root.child(
                div()
                    .p(px(24.))
                    .text_color(colors.text_error)
                    .child(message.clone()),
            ),
            State::Open(reader) => div().size_full().child(reader.clone()),
        }
    }
}

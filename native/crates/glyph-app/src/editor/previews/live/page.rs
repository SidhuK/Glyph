use futures::{StreamExt as _, channel::mpsc};
use gpui::{
    AppContext as _, Context, Entity, EventEmitter, Hsla, IntoElement, Pixels, Render,
    SharedString, Task, Window, div, prelude::*, px,
};

use super::{
    document::{Told, document},
    web::WebPage,
};
use crate::theme::{ActiveTheme as _, Theme, color::fade};

const FIRST: Pixels = px(240.);
const TALLEST: Pixels = px(4000.);
const ERROR_PADDING: Pixels = px(24.);

pub enum LivePageEvent {
    Resized,
}

pub struct LivePage {
    web: WebPage,
    source: SharedString,
    colors: (Hsla, Hsla),
    height: Pixels,
    failure: Option<SharedString>,
    _reports: Task<()>,
}

impl EventEmitter<LivePageEvent> for LivePage {}

fn colors(theme: &Theme) -> (Hsla, Hsla) {
    (theme.colors.text_primary, theme.colors.bg_inset)
}

impl LivePage {
    pub fn open(
        source: SharedString,
        window: &mut Window,
        cx: &mut gpui::App,
    ) -> Result<Entity<Self>, String> {
        let (told, mut reports) = mpsc::unbounded();
        let web = WebPage::open(told, window, cx)?;
        let colors = colors(cx.theme());
        let page = cx.new(|cx| Self {
            web,
            source,
            colors,
            height: FIRST,
            failure: None,
            _reports: cx.spawn(async move |page: gpui::WeakEntity<Self>, cx| {
                while let Some(report) = reports.next().await {
                    if page.update(cx, |page, cx| page.hear(report, cx)).is_err() {
                        break;
                    }
                }
            }),
        });
        page.update(cx, |page, cx| page.load(cx));
        Ok(page)
    }

    pub fn height(&self) -> Pixels {
        self.height
    }

    pub fn follow(&mut self, theme: &Theme, cx: &mut Context<Self>) {
        if self.colors != colors(theme) {
            self.colors = colors(theme);
            self.load(cx);
        }
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let (ink, paper) = self.colors;
        self.failure = None;
        self.web.native.set_background(paper, cx);
        self.web.show(&document(&self.source, ink, paper));
    }

    fn hear(&mut self, report: Told, cx: &mut Context<Self>) {
        match report {
            Told::Height(height) => {
                self.height = px(height.ceil()).clamp(px(1.), TALLEST);
                cx.emit(LivePageEvent::Resized);
            }
            Told::Failed(reason) => self.failure = Some(reason.into()),
        }
        cx.notify();
    }
}

impl Render for LivePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let failure = self.failure.clone().map(|reason| {
            div()
                .absolute()
                .inset_0()
                .p(ERROR_PADDING)
                .flex()
                .items_center()
                .justify_center()
                .occlude()
                .bg(fade(theme.colors.bg_primary, 92.))
                .text_size(theme.scale.text.sm)
                .text_color(theme.colors.status_danger_fg)
                .child(reason)
        });
        div()
            .relative()
            .size_full()
            .child(
                div().id("live-page").size_full().overflow_y_scroll().child(
                    div()
                        .w_full()
                        .min_h_full()
                        .h(self.height)
                        .child(self.web.native.clone()),
                ),
            )
            .children(failure)
    }
}

use gpui::{
    App, AppContext as _, Bounds, Context, Entity, FocusHandle, IntoElement, KeyDownEvent, Pixels,
    Point, Render, Size, Subscription, TitlebarOptions, Window, div, point, prelude::*, px, size,
};

use super::{
    WindowRole, follow_backdrop, hide, is_hidden,
    open::{reveal, window_with},
    open_window,
};
use crate::{
    commands::{Command, register_in_any_window},
    palette::{Palette, PaletteDismissed, quick_search},
    platform::{Backdrop, Screen, float_window, place_window, window_options},
    shell::{ShellContext, main_context},
    t,
    theme::ActiveTheme as _,
};

const WIDTH: f32 = 560.;
const FIRST_HEIGHT: f32 = 120.;
const MIN_HEIGHT: f32 = 52.;
const MAX_HEIGHT: f32 = 600.;
const TOP: f32 = 0.2;
const RADIUS: f32 = 20.;

pub(super) fn init(cx: &mut App) {
    register_in_any_window(Command::OpenQuickSearch, cx, |_, _| true, |_, cx| show(cx));
}

pub struct QuickSearch {
    palette: Option<Entity<Palette>>,
    focus: FocusHandle,
    fitted: Option<Pixels>,
    corner: Option<Point<Pixels>>,
    was_active: bool,
    _dismissed: Option<Subscription>,
    _activation: Subscription,
}

pub fn toggle(cx: &mut App) {
    let shown = window_with(&WindowRole::QuickSearch, cx)
        .filter(|window| cx.active_window() == Some(*window))
        .filter(|window| !is_hidden(window.window_id(), cx));
    let Some(window) = shown else {
        return show(cx);
    };
    if let Err(error) = window.update(cx, |_, window, cx| hide(window, cx)) {
        tracing::warn!(%error, "quick search was already closed");
    }
}

pub fn show(cx: &mut App) {
    cx.defer(|cx| {
        let context = main_context(cx);
        let opening = open(cx);
        cx.spawn(async move |cx| {
            let Some(window) = opening.await else {
                return;
            };
            let shown = window.update(cx, |root, window, cx| {
                if let Some(search) = search_in(&root, cx) {
                    search.update(cx, |search, cx| search.start(context, window, cx));
                }
                reveal(window, cx);
            });
            if let Err(error) = shown {
                tracing::warn!(%error, "quick search closed while it was shown");
            }
        })
        .detach();
    });
}

fn search_in(root: &gpui::AnyView, cx: &App) -> Option<Entity<QuickSearch>> {
    let root = root.clone().downcast::<gpui_base::Root>().ok()?;
    root.read(cx).view().clone().downcast().ok()
}

fn open(cx: &mut App) -> super::OpeningWindow {
    let first = size(px(WIDTH), px(FIRST_HEIGHT));
    let mut options = window_options(
        "Quick Search",
        (first, size(px(WIDTH), px(MIN_HEIGHT))),
        Backdrop::FloatingCard.appearance(),
        cx,
    );
    options.titlebar = None::<TitlebarOptions>;
    options.is_resizable = false;
    options.is_minimizable = false;
    options.window_decorations = Some(gpui::WindowDecorations::Client);
    open_window(WindowRole::QuickSearch, options, cx, |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            hide(window, cx);
            false
        });
        if let Err(error) = float_window(window) {
            tracing::warn!(%error, "quick search does not stay above other windows");
        }
        window.set_window_title("Quick Search");
        follow_backdrop(window, cx);
        cx.new(|cx| QuickSearch::new(window, cx))
    })
}

fn placed(height: Pixels, screen: &Screen) -> Bounds<Pixels> {
    let area = screen.usable;
    let left = area.origin.x + (area.size.width - px(WIDTH)).max(px(0.)) / 2.;
    let top = area.origin.y + area.size.height * TOP;
    Bounds::new(point(left, top), size(px(WIDTH), height))
}

fn kept_on_screen(mut bounds: Bounds<Pixels>, screen: &Screen) -> Bounds<Pixels> {
    let area = screen.usable;
    let lowest = area.bottom() - bounds.size.height;
    bounds.origin.y = bounds.origin.y.min(lowest.max(area.origin.y));
    bounds
}

impl QuickSearch {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let activation = cx.observe_window_activation(window, |search, window, cx| {
            if window.is_window_active() {
                search.was_active = true;
            } else if std::mem::take(&mut search.was_active) {
                hide(window, cx);
            }
        });
        Self {
            palette: None,
            focus: cx.focus_handle(),
            fitted: None,
            corner: None,
            was_active: false,
            _dismissed: None,
            _activation: activation,
        }
    }

    fn start(
        &mut self,
        context: Option<ShellContext>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.was_active = window.is_window_active();
        self.palette = context.map(|context| quick_search(context, window, cx));
        self._dismissed = self.palette.as_ref().map(|palette| {
            cx.subscribe_in(palette, window, |_, _, _: &PaletteDismissed, window, cx| {
                hide(window, cx);
            })
        });
        match &self.palette {
            Some(palette) => palette.update(cx, |palette, cx| palette.focus_input(window, cx)),
            None => window.focus(&self.focus, cx),
        }
        let height = self.fitted.unwrap_or(px(FIRST_HEIGHT));
        if let Some(screen) = Screen::of(window, cx) {
            let bounds = placed(height, &screen);
            self.corner = Some(bounds.origin);
            place(window, kept_on_screen(bounds, &screen), cx);
        }
        cx.notify();
    }

    fn fit(&mut self, content: Size<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let height = content.height.ceil().clamp(px(MIN_HEIGHT), px(MAX_HEIGHT));
        if self.fitted.replace(height) == Some(height) {
            return;
        }
        if let (Some(corner), Some(screen)) = (self.corner, Screen::of(window, cx)) {
            let shown = Bounds::new(corner, size(px(WIDTH), height));
            place(window, kept_on_screen(shown, &screen), cx);
        }
    }
}

fn place(window: &Window, bounds: Bounds<Pixels>, cx: &App) {
    if let Err(error) = place_window(window, bounds, cx) {
        tracing::warn!(%error, "quick search could not be placed");
    }
}

impl Render for QuickSearch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let search = cx.entity();
        let measure = gpui::canvas(
            move |bounds, window, cx| {
                window.defer(cx, move |window, cx| {
                    search.update(cx, |search, cx| search.fit(bounds.size, window, cx));
                });
            },
            |_, (), _, _| {},
        );
        let theme = cx.theme();
        let empty = self.palette.is_none().then(|| {
            div()
                .id("quick-search-empty")
                .track_focus(&self.focus)
                .flex()
                .min_h(px(120.))
                .items_center()
                .justify_center()
                .p(px(24.))
                .text_center()
                .text_size(theme.scale.text.base)
                .text_color(theme.colors.text_tertiary)
                .child(t!("quickSearch.noSpace"))
        });
        div()
            .size_full()
            .on_key_down(cx.listener(|_, event: &KeyDownEvent, window, cx| {
                if event.keystroke.key == "escape" {
                    hide(window, cx);
                }
            }))
            .child(
                div()
                    .debug_selector(|| "quick-search".into())
                    .relative()
                    .w_full()
                    .overflow_hidden()
                    .rounded(px(RADIUS))
                    .bg(theme.colors.floating_surface_bg)
                    .text_color(theme.colors.text_primary)
                    .child(measure.absolute().inset_0())
                    .children(empty)
                    .children(self.palette.clone()),
            )
    }
}

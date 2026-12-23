use std::time::Instant;

use gpui::{
    App, Axis, Context, FontWeight, IntoElement, KeyDownEvent, Render, Role, Window, div,
    linear_color_stop, linear_gradient, prelude::*, px,
};

use super::{
    colors::faint,
    layout::{BOTTOM, BOTTOM_WITHOUT_YEAR, SIDE, TOP, WIDEST},
    page::HomePage,
};
use crate::{
    t,
    theme::{ActiveTheme as _, motion::Curve},
    ui::{FocusRing as _, Named as _, animate, fitted, show_span},
};

const TOP_FADE: f32 = 22.;
const FADE_ABOVE_TRAY: f32 = 28.;
const FADE_INTO_TRAY: f32 = 22.;
const CLOSED_TRAY: f32 = 92.;
const OPEN_TRAY: f32 = 252.;
const OPEN_TRAY_NARROW: f32 = 180.;
const CARD_MARGIN: f32 = 60.;
const NARROW: f32 = 680.;
pub(super) const UNFOLD: std::time::Duration = std::time::Duration::from_millis(320);

impl HomePage {
    fn tray_room(&self, cx: &App) -> f32 {
        if !self.shows_year(cx) {
            return 0.;
        }
        match self.tray.read(cx).is_open() {
            false => CLOSED_TRAY,
            true if self.size.width <= px(NARROW) => OPEN_TRAY_NARROW,
            true => OPEN_TRAY,
        }
    }

    pub(super) fn show_card(&self, path: &str, cx: &mut Context<Self>) {
        let notes = self.scene.iter().flat_map(|scene| &scene.cards.notes);
        let Some(index) = notes.into_iter().position(|note| note.note_path == path) else {
            return;
        };
        let Some(spot) = self.layout.cards.spots.get(index) else {
            return;
        };
        let bottom = spot.y + spot.height + CARD_MARGIN + self.tray_room(cx);
        let span = px(spot.y - CARD_MARGIN)..px(bottom);
        show_span(&self.scroll, Axis::Vertical, span);
        cx.notify();
    }

    fn tray_height(&self, window: &mut Window, cx: &mut Context<Self>) -> f32 {
        let target = self.tray_room(cx);
        let id = format!("home-tray-{}", cx.entity_id());
        animate(id, target, (UNFOLD, Curve::OutQuint), window, cx)
    }

    fn render_notice(&self, cx: &Context<Self>) -> Option<impl IntoElement + use<>> {
        let theme = cx.theme();
        let colors = theme.colors;
        let error = self.error(cx);
        let is_empty = self.scene.as_ref().is_some_and(|scene| {
            scene.request.span.is_none()
                && scene.activity.count == 0
                && scene.cards.notes.is_empty()
        });
        let notice = div()
            .absolute()
            .top(px(self.layout.cards_top))
            .left_0()
            .flex()
            .flex_col()
            .items_start()
            .gap(px(8.))
            .text_size(px(13.))
            .line_height(px(20.))
            .font_weight(FontWeight::NORMAL)
            .text_color(colors.text_secondary);
        match error {
            Some(error) => Some(
                notice.child(t!("home.loadError", message = error)).child(
                    div()
                        .id("home-retry")
                        .cursor_pointer()
                        .named(Role::Button, t!("home.retry"))
                        .tab_index(0)
                        .inner_focus_ring(cx)
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(colors.text_primary)
                        .child(t!("home.retry"))
                        .on_click(cx.listener(|page, _, _, cx| page.retry(cx))),
                ),
            ),
            None => is_empty.then(|| notice.child(t!("home.empty"))),
        }
    }

    fn render_column(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let now = self.clock.tick(Instant::now());
        self.ghosts.retain(|ghost| !ghost.motion.is_faded(now));
        let notice = self.render_notice(cx).map(IntoElement::into_any_element);
        let layout = self.layout.clone();
        let bottom = match self.shows_year(cx) {
            true => BOTTOM,
            false => BOTTOM_WITHOUT_YEAR,
        };
        let column = div()
            .relative()
            .mx_auto()
            .mt(px(TOP))
            .w(px(layout.width))
            .h(px(layout.height(bottom) - TOP));
        let Some(scene) = self.scene.clone() else {
            return column.children(notice).into_any_element();
        };
        let cards = self.render_cards(&scene, &layout, now, window, cx);
        let shelf = self.render_shelf(&scene, &layout, now, window, cx);
        let leaving_folders = self.render_leaving_folders(now, window, cx);
        let moves = [&self.card_moves, &self.folder_moves, &self.lifts];
        if !self.ghosts.is_empty() || moves.iter().any(|moves| moves.is_moving(now)) {
            window.request_animation_frame();
        }
        self.art.trim(window);
        column
            .child(self.render_leaving_cards(now, cx))
            .children(cards)
            .children(self.render_heading(&scene, layout.heading_top, cx))
            .children(shelf)
            .child(leaving_folders)
            .children(notice)
            .into_any_element()
    }

    fn pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if event.keystroke.key == "escape"
            && !event.keystroke.modifiers.modified()
            && self.step_back(window, cx)
        {
            cx.stop_propagation();
        }
    }
}

impl HomePage {
    fn render_content(&mut self, window: &mut Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        self.sync(window, cx);
        if cx.reduce_motion() {
            self.settle_down();
        }
        if self.is_flying && self.scroll.offset().y < px(0.) {
            self.is_flying = false;
        }
        let tray = self.tray_height(window, cx);
        let column = self.render_column(window, cx);
        let background = cx.theme().colors.bg_primary;
        let clear = faint(background);
        let fade_to = |angle| {
            linear_gradient(
                angle,
                linear_color_stop(background, 0.),
                linear_color_stop(clear, 1.),
            )
        };
        div()
            .relative()
            .size_full()
            .child(
                div()
                    .id("home-pane")
                    .tab_group()
                    .size_full()
                    .overflow_y_scroll()
                    .track_scroll(&self.scroll)
                    .child(column),
            )
            .child(
                div()
                    .absolute()
                    .top_0()
                    .left_0()
                    .w_full()
                    .h(px(TOP_FADE))
                    .bg(fade_to(180.)),
            )
            .when(self.shows_year(cx), |page| {
                page.child(
                    div()
                        .absolute()
                        .left_0()
                        .bottom(px(tray - FADE_INTO_TRAY))
                        .w_full()
                        .h(px(FADE_ABOVE_TRAY + FADE_INTO_TRAY))
                        .bg(fade_to(0.)),
                )
                .child(
                    div()
                        .absolute()
                        .left_0()
                        .bottom_0()
                        .occlude()
                        .flex()
                        .flex_col()
                        .justify_end()
                        .items_center()
                        .w_full()
                        .h(px(tray - FADE_INTO_TRAY))
                        .px(px(SIDE))
                        .bg(background)
                        .child(
                            div()
                                .flex_none()
                                .w_full()
                                .max_w(px(WIDEST))
                                .child(self.tray.clone()),
                        ),
                )
            })
            .into_any_element()
    }
}

impl Render for HomePage {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .id("notes-home")
            .debug_selector(|| "notes-home".into())
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::pressed))
            .size_full()
            .overflow_hidden()
            .bg(cx.theme().colors.bg_primary)
            .child(fitted(
                |page: &mut Self, size, window, cx| {
                    page.size = size;
                    page.render_content(window, cx)
                },
                cx,
            ))
    }
}

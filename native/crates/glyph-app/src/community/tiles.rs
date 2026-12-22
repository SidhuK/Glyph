use std::{f32::consts::TAU, time::Duration};

use glyph_core::community_invite::CommunityAction;
use gpui::{
    AnyElement, App, BoxShadow, Context, Entity, EventEmitter, FocusHandle, FontWeight, Hsla,
    IntoElement, Render, SharedString, Subscription, Window, div, point, prelude::*, px, relative,
    white,
};

use super::{
    ActionDone, Community, brand,
    motion::{Clock, between, progress},
};
use crate::{
    assets::IconName,
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, hex, mix},
        motion::{Curve, SPRING_SNAPPY},
    },
    ui::{FocusRing as _, Icon, animate},
};

const ACTIONS: [CommunityAction; 2] = [CommunityAction::Starred, CommunityAction::Joined];
const LIFT: Duration = Duration::from_millis(220);
const SPARKS: usize = 10;
const SPARK_SECONDS: f32 = 0.7;
const POP_SECONDS: f32 = 0.52;
const POP_SIZES: [(f32, f32); 3] = [(0., 1.), (0.4, 1.22), (1., 1.)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TileLayout {
    Row,
    Card,
}

pub(super) struct TilePreview(pub Option<CommunityAction>);

pub struct CommunityTiles {
    community: Entity<Community>,
    layout: TileLayout,
    focus: [FocusHandle; 2],
    hovered: Option<CommunityAction>,
    previewed: Option<CommunityAction>,
    celebration: Option<(CommunityAction, Clock)>,
    _changes: [Subscription; 2],
}

impl EventEmitter<TilePreview> for CommunityTiles {}

struct TileText {
    title: SharedString,
    description: SharedString,
    call: SharedString,
}

fn text_of(action: CommunityAction, is_done: bool) -> TileText {
    match (action, is_done) {
        (CommunityAction::Starred, false) => TileText {
            title: t!("community.github.title"),
            description: t!("community.github.description"),
            call: t!("community.github.cta"),
        },
        (CommunityAction::Starred, true) => TileText {
            title: t!("community.github.doneTitle"),
            description: t!("community.github.doneDescription"),
            call: t!("community.github.doneCta"),
        },
        (CommunityAction::Joined, false) => TileText {
            title: t!("community.discord.title"),
            description: t!("community.discord.description"),
            call: t!("community.discord.cta"),
        },
        (CommunityAction::Joined, true) => TileText {
            title: t!("community.discord.doneTitle"),
            description: t!("community.discord.doneDescription"),
            call: t!("community.discord.doneCta"),
        },
    }
}

fn ink(action: CommunityAction, is_dark: bool) -> Hsla {
    hex(match (action, is_dark) {
        (CommunityAction::Starred, false) => 0x8a5a00,
        (CommunityAction::Starred, true) => 0xf5b84a,
        (CommunityAction::Joined, false) => 0x4752e0,
        (CommunityAction::Joined, true) => 0x9aa3ff,
    })
}

fn sparks(color: Hsla, now: f32) -> impl Iterator<Item = AnyElement> {
    let flown = Curve::OutQuint.sample(progress(now, 0., SPARK_SECONDS));
    (0..SPARKS).map(move |index| {
        let is_even = index % 2 == 1;
        let (y, x) = (TAU * index as f32 / SPARKS as f32).sin_cos();
        let distance = flown * if is_even { 22. } else { 32. };
        let size = 6. * (1. - 0.8 * flown);
        div()
            .absolute()
            .left(relative(0.5))
            .top(relative(0.5))
            .ml(px(y * distance - size / 2.))
            .mt(px(-x * distance - size / 2.))
            .size(px(size))
            .rounded(px(if is_even { 1. } else { 3. }))
            .bg(if is_even { white() } else { color })
            .opacity(1. - flown)
            .into_any_element()
    })
}

fn switch(action: CommunityAction, is_done: bool, window: &mut Window, cx: &mut App) -> gpui::Div {
    let id = match action {
        CommunityAction::Starred => "community-switch-star",
        CommunityAction::Joined => "community-switch-join",
    };
    let target = if is_done { 1. } else { 0. };
    let on = animate(id, target, (SPRING_SNAPPY, Curve::SpringSnappy), window, cx);
    let theme = cx.theme();
    let ink = ink(action, theme.is_dark());
    let track = mix(
        brand(action),
        100. * on.clamp(0., 1.),
        theme.colors.bg_tertiary,
    );
    div()
        .relative()
        .flex_none()
        .w(px(32.))
        .h(px(18.))
        .rounded_full()
        .bg(track)
        .when(!is_done, |track| {
            track.border_1().border_color(theme.colors.border_light)
        })
        .child(
            div()
                .absolute()
                .top(px(if is_done { 2. } else { 1. }))
                .left(px(if is_done { 2. } else { 1. } + 14. * on))
                .flex()
                .items_center()
                .justify_center()
                .size(px(14.))
                .rounded_full()
                .bg(white())
                .shadow_xs()
                .child(
                    div().opacity(on.clamp(0., 1.)).child(
                        Icon::new(IconName::Tick02Icon)
                            .size(px(10.))
                            .stroke(3.)
                            .color(ink),
                    ),
                ),
        )
}

impl CommunityTiles {
    pub fn new(layout: TileLayout, cx: &mut Context<Self>) -> Self {
        let community = Community::shared(cx);
        Self {
            layout,
            focus: ACTIONS.map(|_| cx.focus_handle().tab_stop(true)),
            hovered: None,
            previewed: None,
            celebration: None,
            _changes: [
                cx.observe(&community, |_, _, cx| cx.notify()),
                cx.subscribe(&community, |tiles, _, ActionDone(action), cx| {
                    tiles.celebration = Some((*action, Clock::start()));
                    cx.notify();
                }),
            ],
            community,
        }
    }

    fn preview(&mut self, window: &Window, cx: &mut Context<Self>) {
        let mut focused = ACTIONS.iter().zip(&self.focus);
        let focused = focused.find(|(_, focus)| focus.is_focused(window));
        let previewed = self.hovered.or(focused.map(|(action, _)| *action));
        if self.previewed != previewed {
            self.previewed = previewed;
            cx.emit(TilePreview(previewed));
        }
    }

    fn celebrated(&mut self, action: CommunityAction, window: &Window, cx: &App) -> Option<f32> {
        let (celebrated, clock) = self.celebration.as_ref()?;
        if *celebrated != action {
            return None;
        }
        let now = clock.seconds(window, cx);
        if now > SPARK_SECONDS {
            self.celebration = None;
            return None;
        }
        Some(now)
    }

    fn badge(
        &mut self,
        action: CommunityAction,
        is_done: bool,
        window: &Window,
        cx: &App,
    ) -> gpui::Div {
        let celebrated = self.celebrated(action, window, cx);
        let is_dark = cx.theme().is_dark();
        let color = brand(action);
        let (background, ink) = match (is_done, action) {
            (false, _) => (fade(color, 16.), ink(action, is_dark)),
            (true, CommunityAction::Starred) => (color, hex(0x4a2f00)),
            (true, CommunityAction::Joined) => (color, white()),
        };
        let icon = match action {
            CommunityAction::Starred if is_done => IconName::StarFilledIcon,
            CommunityAction::Starred => IconName::StarIcon,
            CommunityAction::Joined => IconName::DiscordIcon,
        };
        let popped = celebrated.map_or(1., |now| {
            between(&POP_SIZES, progress(now, 0., POP_SECONDS))
        });
        let (side, radius) = match self.layout {
            TileLayout::Row => (34., 10.),
            TileLayout::Card => (38., 12.),
        };
        div()
            .relative()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .size(px(side))
            .rounded(px(radius))
            .bg(background)
            .child(
                Icon::new(icon)
                    .size(px(20. * popped))
                    .stroke(1.8)
                    .color(ink),
            )
            .children(celebrated.into_iter().flat_map(|now| sparks(color, now)))
    }

    fn tile(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let action = ACTIONS[index];
        let is_done = self.community.read(cx).is_done(action);
        let is_hovered = self.hovered == Some(action);
        let id = SharedString::from(format!("community-tile-{index}"));
        let lift = if is_hovered { 1. } else { 0. };
        let lift = animate(id, lift, (LIFT, Curve::OutQuint), window, cx);
        let badge = self.badge(action, is_done, window, cx);
        let switch = switch(action, is_done, window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let color = brand(action);
        let text = text_of(action, is_done);
        let is_row = self.layout == TileLayout::Row;
        let title = div()
            .text_size(px(if is_row { 13. } else { 13.5 }))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text_primary)
            .child(text.title);
        let description = div()
            .text_size(px(if is_row { 11.5 } else { 12. }))
            .line_height(relative(if is_row { 1.35 } else { 1.45 }))
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_secondary)
            .child(text.description);
        let border = if is_done {
            mix(color, 60., colors.border_light)
        } else {
            mix(color, 50. * lift, colors.border_light)
        };
        let background = if is_done {
            mix(color, 7., colors.bg_secondary)
        } else {
            mix(color, 3. * lift, colors.bg_secondary)
        };
        let call_ink = if is_done {
            colors.text_tertiary
        } else {
            ink(action, theme.is_dark())
        };
        let content = if is_row {
            div()
                .flex()
                .items_center()
                .gap(px(10.))
                .py(px(10.))
                .px(px(12.))
                .child(badge)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .flex_1()
                        .min_w_0()
                        .gap(px(1.))
                        .child(title)
                        .child(description),
                )
                .child(switch)
        } else {
            let logo = match action {
                CommunityAction::Starred => IconName::GithubIcon,
                CommunityAction::Joined => IconName::DiscordIcon,
            };
            div()
                .flex()
                .flex_col()
                .h_full()
                .gap(px(3.))
                .p(px(12.))
                .child(
                    div()
                        .flex()
                        .items_start()
                        .justify_between()
                        .mb(px(8.))
                        .child(badge)
                        .child(switch),
                )
                .child(title)
                .child(description)
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap(px(5.))
                        .mt_auto()
                        .pt(px(10.))
                        .text_size(px(12.))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(call_ink)
                        .child(Icon::new(logo).size(px(13.)))
                        .child(text.call),
                )
        };
        content
            .id(("community-tile", index))
            .track_focus(&self.focus[index])
            .relative()
            .top(px(-2. * lift))
            .flex_1()
            .min_w_0()
            .rounded(px(14.))
            .border_1()
            .border_color(border)
            .bg(background)
            .shadow(vec![BoxShadow {
                color: color.opacity(lift),
                offset: point(px(0.), px(12.)),
                blur_radius: px(14.),
                spread_radius: px(-18.),
                inset: false,
            }])
            .line_height(relative(1.3))
            .cursor_pointer()
            .active(|tile| tile.top_0())
            .focus_ring(cx)
            .on_hover(cx.listener(move |tiles, is_hovered, window, cx| {
                tiles.hovered = if *is_hovered {
                    Some(action)
                } else {
                    tiles.hovered.filter(|hovered| *hovered != action)
                };
                tiles.preview(window, cx);
                cx.notify();
            }))
            .on_click(cx.listener(move |tiles, _, window, cx| {
                tiles
                    .community
                    .update(cx, |community, cx| community.act(action, window, cx));
            }))
    }
}

impl Render for CommunityTiles {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.preview(window, cx);
        let tiles = [self.tile(0, window, cx), self.tile(1, window, cx)];
        div().flex().w_full().gap(px(10.)).children(tiles)
    }
}

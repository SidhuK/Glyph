use std::time::Duration;

use glyph_core::community_invite::CommunityAction;
use gpui::{
    App, Context, Entity, FocusHandle, Focusable, FontWeight, IntoElement, Render, SharedString,
    Subscription, Task, Window, div, prelude::*, px,
};

use super::{
    ActionDone, Community, CommunityTiles, TileLayout,
    hero::Hero,
    how_to::HowTo,
    invite::{may_invite, stop_inviting},
    motion::{Clock, Rises as _},
    tiles::TilePreview,
};
use crate::{
    shell::ShellSettings,
    t,
    theme::{
        ActiveTheme as _,
        color::{hex, mix},
    },
    ui::{Button, ButtonSize, ButtonVariant, FocusRing as _, Named as _},
};

const SUCCESS_HOLD: Duration = Duration::from_millis(1200);
const EYEBROW_TRACKING: f32 = 1.7;
const EYEBROW_START: u32 = 0xd99419;
const EDGE: f32 = 32.;

type Close = Box<dyn Fn(&mut Window, &mut App)>;

pub(super) struct InviteDialog {
    focus: FocusHandle,
    later_focus: FocusHandle,
    community: Entity<Community>,
    hero: Entity<Hero>,
    how_to: Entity<HowTo>,
    tiles: Entity<CommunityTiles>,
    previewed: Option<CommunityAction>,
    clock: Clock,
    close: Option<Close>,
    advance: Option<Task<()>>,
    _changes: [Subscription; 4],
}

impl Focusable for InviteDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl InviteDialog {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let community = Community::shared(cx);
        let tiles = cx.new(|cx| CommunityTiles::new(TileLayout::Row, cx));
        let changes = [
            cx.observe(&community, |invite, _, cx| {
                invite.follow(cx);
                cx.notify();
            }),
            cx.subscribe(&community, |invite, _, _: &ActionDone, cx| invite.hold(cx)),
            cx.subscribe(&tiles, |invite, _, TilePreview(action), cx| {
                invite.previewed = *action;
                invite.advance = None;
                invite.follow(cx);
            }),
            cx.observe_global_in::<ShellSettings>(window, |invite, window, cx| {
                if !may_invite(cx) {
                    invite.dismiss(window, cx);
                }
            }),
        ];
        let next = Self::next_step(&community, cx);
        Self {
            focus: cx.focus_handle(),
            later_focus: cx.focus_handle(),
            hero: cx.new(|cx| Hero::new(&community, cx)),
            how_to: cx.new(|cx| HowTo::new(&community, next, cx)),
            community,
            tiles,
            previewed: None,
            clock: Clock::start(),
            close: None,
            advance: None,
            _changes: changes,
        }
    }

    pub fn opened(
        &mut self,
        close: impl Fn(&mut Window, &mut App) + 'static,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close = Some(Box::new(close));
        self.later_focus.focus(window, cx);
    }

    fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(close) = self.close.take() {
            window.defer(cx, move |window, cx| close(window, cx));
        }
    }

    fn next_step(community: &Entity<Community>, cx: &App) -> CommunityAction {
        if community.read(cx).is_done(CommunityAction::Starred) {
            CommunityAction::Joined
        } else {
            CommunityAction::Starred
        }
    }

    fn follow(&mut self, cx: &mut Context<Self>) {
        if self.advance.is_some() {
            return;
        }
        let next = Self::next_step(&self.community, cx);
        let shown = self.previewed.unwrap_or(next);
        self.how_to.update(cx, |how_to, cx| how_to.show(shown, cx));
    }

    fn hold(&mut self, cx: &mut Context<Self>) {
        self.advance = Some(cx.spawn(async move |invite, cx| {
            cx.background_executor().timer(SUCCESS_HOLD).await;
            let shown = invite.update(cx, |invite, cx| {
                invite.advance = None;
                invite.follow(cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the invitation closed before its next step");
            }
        }));
    }

    fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let community = self.community.read(cx);
        let is_any_done = community.is_done(CommunityAction::Starred)
            || community.is_done(CommunityAction::Joined);
        let later = if is_any_done {
            t!("community.done")
        } else {
            t!("community.later")
        };
        let colors = cx.theme().colors;
        div()
            .flex()
            .items_center()
            .justify_between()
            .pt(px(12.))
            .px(px(24.))
            .pb(px(16.))
            .child(
                div()
                    .id("stop-inviting")
                    .named_button(t!("community.dontAskAgain"))
                    .tab_index(0)
                    .rounded(cx.theme().radius.sm)
                    .inner_focus_ring(cx)
                    .py(px(4.))
                    .text_size(px(12.))
                    .text_color(colors.text_tertiary)
                    .cursor_pointer()
                    .hover(|link| link.text_color(colors.text_secondary).underline())
                    .child(t!("community.dontAskAgain"))
                    .on_click(cx.listener(|invite, _, window, cx| {
                        invite.dismiss(window, cx);
                        stop_inviting(window, cx);
                    })),
            )
            .child(
                Button::new("close-invite", later)
                    .variant(ButtonVariant::Quiet)
                    .size(ButtonSize::Small)
                    .focused_by(&self.later_focus)
                    .on_click(cx.listener(|invite, _, window, cx| invite.dismiss(window, cx))),
            )
    }
}

fn eyebrow(text: SharedString) -> impl IntoElement {
    let text = text.to_uppercase();
    let last = text.chars().count().saturating_sub(1).max(1) as f32;
    let (start, end) = (hex(EYEBROW_START), super::brand(CommunityAction::Joined));
    let letters = text.chars().enumerate().map(move |(index, letter)| {
        div()
            .text_color(mix(end, 100. * index as f32 / last, start))
            .when(letter == ' ', |space| space.w(px(3.)))
            .child(letter.to_string())
    });
    div()
        .flex()
        .justify_center()
        .gap(px(EYEBROW_TRACKING))
        .mb(px(8.))
        .text_size(px(10.5))
        .line_height(px(14.))
        .font_weight(FontWeight::SEMIBOLD)
        .children(letters)
}

impl Render for InviteDialog {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let now = self.clock.seconds(window, cx);
        let footer = self.footer(cx);
        let colors = cx.theme().colors;
        div()
            .id("community-invite")
            .key_context("CommunityInvite")
            .track_focus(&self.focus)
            .flex()
            .flex_col()
            .w_full()
            .max_h(window.viewport_size().height - px(EDGE))
            .overflow_y_scroll()
            .rounded(px(20.))
            .bg(colors.bg_primary)
            .text_color(colors.text_primary)
            .child(self.hero.clone())
            .child(
                div()
                    .flex()
                    .flex_col()
                    .mt(px(-18.))
                    .px(px(24.))
                    .pb(px(4.))
                    .child(
                        div()
                            .rises(0.12, now)
                            .child(eyebrow(t!("community.eyebrow"))),
                    )
                    .child(
                        div()
                            .rises(0.18, now)
                            .text_center()
                            .text_size(px(20.))
                            .line_height(px(24.))
                            .font_weight(FontWeight::BOLD)
                            .child(t!("community.title")),
                    )
                    .child(
                        div().rises(0.24, now).flex().justify_center().child(
                            div()
                                .max_w(px(420.))
                                .mt(px(6.))
                                .text_center()
                                .text_size(px(13.))
                                .line_height(px(19.5))
                                .text_color(colors.text_secondary)
                                .child(t!("community.description")),
                        ),
                    )
                    .child(div().rises(0.3, now).mt(px(14.)).child(self.how_to.clone()))
                    .child(div().rises(0.38, now).mt(px(10.)).child(self.tiles.clone())),
            )
            .child(footer)
    }
}

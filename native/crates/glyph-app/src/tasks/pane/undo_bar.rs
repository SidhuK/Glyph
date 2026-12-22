use glyph_core::tasks::held::UNDO_NOTICE;
use gpui::{
    Animation, AnimationExt as _, AnyElement, Context, FontWeight, IntoElement, Window, div,
    prelude::*, px, relative,
};

use super::TasksPane;
use crate::{
    assets::IconName,
    t,
    tasks::state::{UNDO_EXIT, UndoKind, UndoNotice},
    theme::{
        ActiveTheme as _,
        color::fade,
        motion::{Curve, SPRING_SMOOTH},
    },
    ui::{Icon, Pressable, animate},
};

const SHOWN: usize = 3;
const STEP: f32 = 6.;
const SHRINK: f32 = 0.05;
const HEIGHT: f32 = 32.;
const BOTTOM: f32 = 20.;
const RISE: f32 = 12.;
const FALL: f32 = 8.;
const HAIRLINE_INSET: f32 = 14.;

impl TasksPane {
    fn render_hairline(notice: &UndoNotice, is_paused: bool, cx: &Context<Self>) -> AnyElement {
        let remaining = notice.remaining();
        let line = div()
            .absolute()
            .bottom_0()
            .left(px(HAIRLINE_INSET))
            .right(px(HAIRLINE_INSET))
            .h(px(1.));
        let ink = fade(cx.theme().colors.toast_text, 55.);
        let bar = div().h_full().bg(ink);
        let bar = match is_paused {
            true => bar.w(relative(remaining)).into_any_element(),
            false => bar
                .with_animation(
                    ("drain", notice.id * 2 + usize::from(remaining < 1.)),
                    Animation::new(UNDO_NOTICE.mul_f32(remaining.max(0.01))),
                    move |bar, progress| bar.w(relative(remaining * (1. - progress))),
                )
                .into_any_element(),
        };
        line.child(bar).into_any_element()
    }

    fn render_notice(
        &self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let tasks = self.tasks.read(cx);
        let undo = tasks.undo();
        let notice = &undo.shown()[index];
        let (id, is_leaving) = (notice.id, notice.is_leaving);
        let label = match notice.kind {
            UndoKind::Completed => t!("tasks.completedToast"),
            UndoKind::Updated => t!("tasks.statusChangedToast"),
        };
        let hairline = Self::render_hairline(notice, undo.is_paused(), cx);
        let depth = index.min(SHOWN - 1) as f32;
        let is_front = index == 0;
        let depth = animate(
            format!("undo-depth-{id}"),
            depth,
            (SPRING_SMOOTH, Curve::SpringSmooth),
            window,
            cx,
        );
        let gone = animate(
            format!("undo-gone-{id}"),
            f32::from(u8::from(is_leaving)),
            (UNDO_EXIT, Curve::Ease),
            window,
            cx,
        );
        let theme = cx.theme();
        let (text, fill) = (theme.colors.toast_text, theme.colors.toast_fill);
        let owner = self.tasks.clone();
        let button = Pressable::new("undo")
            .selector("undo")
            .h(px(24.))
            .px(px(10.))
            .rounded_full()
            .font_weight(FontWeight::SEMIBOLD)
            .hover_fill(fade(text, 12.))
            .child(t!("tasks.undo"))
            .on_click(move |_, window, cx| {
                owner.update(cx, |tasks, cx| tasks.undo_notice(id, window, cx));
            });
        let inset = px(HEIGHT * SHRINK * depth * 2.);
        div()
            .absolute()
            .bottom(px(STEP * depth - FALL * gone))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .id(("undo-notice", id))
                    .relative()
                    .occlude()
                    .flex()
                    .h(px(HEIGHT))
                    .items_center()
                    .gap(px(8.))
                    .pl(px(12.) - inset)
                    .pr((px(4.) - inset).max(px(0.)))
                    .rounded_full()
                    .overflow_hidden()
                    .bg(fill)
                    .text_color(text)
                    .text_size(theme.scale.text.sm)
                    .when(is_front, |bar| bar.shadow(theme.overlay_shadow()))
                    .opacity(if index < SHOWN { 1. - gone } else { 0. })
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap(px(8.))
                            .when(!is_front, |content| content.opacity(0.))
                            .child(
                                Icon::new(IconName::Tick02Icon)
                                    .size(theme.scale.icon.sm)
                                    .color(theme.colors.palette_green),
                            )
                            .child(label)
                            .child(button),
                    )
                    .when(is_front, |bar| bar.child(hairline))
                    .with_animation(
                        ("undo-in", id),
                        Animation::new(SPRING_SMOOTH)
                            .with_easing(|progress| Curve::SpringSmooth.sample(progress)),
                        |bar, progress| bar.mb(px(-RISE * (1. - progress))),
                    ),
            )
            .into_any_element()
    }

    pub(super) fn render_undo(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let count = self.tasks.read(cx).undo().shown().len();
        if count == 0 {
            return None;
        }
        let bars: Vec<_> = (0..count)
            .rev()
            .map(|index| self.render_notice(index, window, cx))
            .collect();
        Some(
            div()
                .id("undo-stack")
                .absolute()
                .bottom(px(BOTTOM))
                .left_0()
                .right_0()
                .h(px(HEIGHT))
                .on_hover(cx.listener(|pane, is_hovered: &bool, _, cx| {
                    let is_hovered = *is_hovered;
                    pane.tasks
                        .update(cx, |tasks, cx| tasks.hold_undo(is_hovered, cx));
                }))
                .children(bars)
                .into_any_element(),
        )
    }
}

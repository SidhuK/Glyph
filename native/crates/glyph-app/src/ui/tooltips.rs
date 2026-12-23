use std::{rc::Rc, time::Duration};

use gpui::{
    AnyView, App, Bounds, Context, IntoElement, Pixels, Render, Task, Window, deferred, div,
    prelude::*, px,
};
use gpui_base::{Placement, TOP_PRIORITY, TooltipPositioner};

use super::{drift::drift, presence};
use crate::theme::motion::{Curve, FAST};

const SHOW_DELAY: Duration = Duration::from_millis(400);
const WARM_PERIOD: Duration = Duration::from_millis(600);
const FADE_OUT: Duration = Duration::from_millis(60);
const TRIGGER_GAP: f32 = 6.;
const NO_TIME: Duration = Duration::ZERO;

type Build = Rc<dyn Fn(&mut App) -> AnyView>;

#[derive(Clone)]
pub(super) struct Request {
    pub beside: Bounds<Pixels>,
    pub build: Build,
}

struct Shown {
    turn: usize,
    beside: Bounds<Pixels>,
    view: AnyView,
    at_once: bool,
    is_leaving: bool,
}

#[derive(Default)]
pub(super) struct Tooltips {
    shown: Option<Shown>,
    turns: usize,
    is_warm: bool,
    waiting: Option<Task<()>>,
    cooling: Option<Task<()>>,
}

impl Tooltips {
    pub fn request(&mut self, request: Request, cx: &mut Context<Self>) {
        self.cooling = None;
        if self.is_warm {
            self.waiting = None;
            return self.show(request, true, cx);
        }
        self.waiting = Some(cx.spawn(async move |tooltips, cx| {
            cx.background_executor().timer(SHOW_DELAY).await;
            let shown = tooltips.update(cx, |tooltips, cx| tooltips.show(request, false, cx));
            if let Err(error) = shown {
                tracing::debug!(%error, "the window closed before a tooltip was shown");
            }
        }));
    }

    fn show(&mut self, request: Request, at_once: bool, cx: &mut Context<Self>) {
        self.turns += 1;
        self.is_warm = true;
        self.shown = Some(Shown {
            turn: self.turns,
            beside: request.beside,
            view: (request.build)(cx),
            at_once,
            is_leaving: false,
        });
        cx.notify();
    }

    pub fn leave(&mut self, cx: &mut Context<Self>) {
        self.waiting = None;
        let Some(shown) = &mut self.shown else {
            return;
        };
        shown.is_leaving = true;
        self.cooling = Some(cx.spawn(async move |tooltips, cx| {
            cx.background_executor().timer(WARM_PERIOD).await;
            let cooled = tooltips.update(cx, |tooltips, _| tooltips.is_warm = false);
            if let Err(error) = cooled {
                tracing::debug!(%error, "the window closed while a tooltip was cooling");
            }
        }));
        cx.notify();
    }

    pub fn dismiss(&mut self, cx: &mut Context<Self>) {
        self.waiting = None;
        self.cooling = None;
        self.is_warm = false;
        if self.shown.take().is_some() {
            cx.notify();
        }
    }
}

impl Render for Tooltips {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let Some(shown) = &self.shown else {
            return div().into_any_element();
        };
        let entry = if shown.at_once { NO_TIME } else { FAST };
        let opacity = presence(
            ("tooltip", shown.turn),
            !shown.is_leaving,
            (entry, Curve::EaseOut),
            (FADE_OUT, Curve::Linear),
            window,
            cx,
        );
        if shown.is_leaving && opacity <= 0. {
            self.shown = None;
            return div().into_any_element();
        }
        deferred(
            TooltipPositioner::new(shown.beside)
                .offset(px(TRIGGER_GAP))
                .placement(Placement::Bottom)
                .child(drift(shown.view.clone(), opacity, Default::default()).leaving(true)),
        )
        .with_priority(TOP_PRIORITY + 1)
        .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use gpui::{EmptyView, TestAppContext, bounds, point, size};

    use super::*;

    fn request(cx: &mut TestAppContext) -> Request {
        let view: AnyView = cx.new(|_| EmptyView).into();
        Request {
            beside: bounds(point(px(10.), px(10.)), size(px(20.), px(20.))),
            build: Rc::new(move |_| view.clone()),
        }
    }

    #[gpui::test]
    fn a_second_tooltip_shows_at_once_until_the_first_has_cooled(cx: &mut TestAppContext) {
        let asked = request(cx);
        let tooltips = cx.new(|_| Tooltips::default());
        tooltips.update(cx, |tooltips, cx| tooltips.request(asked.clone(), cx));
        cx.run_until_parked();
        tooltips.read_with(cx, |tooltips, _| assert!(tooltips.shown.is_none()));
        cx.executor().advance_clock(SHOW_DELAY);
        cx.run_until_parked();
        tooltips.update(cx, |tooltips, cx| {
            assert!(tooltips.shown.as_ref().is_some_and(|shown| !shown.at_once));
            tooltips.leave(cx);
            tooltips.request(asked.clone(), cx);
            assert!(tooltips.shown.as_ref().is_some_and(|shown| shown.at_once));
            tooltips.leave(cx);
        });
        cx.executor().advance_clock(WARM_PERIOD);
        cx.run_until_parked();
        tooltips.update(cx, |tooltips, cx| {
            tooltips.shown = None;
            tooltips.request(asked, cx);
            assert!(tooltips.shown.is_none());
        });
    }

    #[gpui::test]
    fn a_tooltip_is_gone_once_it_has_faded(cx: &mut TestAppContext) {
        let asked = request(cx);
        cx.update(|cx| cx.set_reduce_motion(false));
        let (tooltips, cx) = cx.add_window_view(|_, _| Tooltips::default());
        tooltips.update(cx, |tooltips, cx| {
            tooltips.show(asked, true, cx);
        });
        cx.run_until_parked();
        tooltips.update(cx, |tooltips, cx| {
            assert!(tooltips.shown.is_some());
            tooltips.leave(cx);
        });
        for _ in 0..4 {
            cx.executor().advance_clock(FADE_OUT);
            tooltips.update(cx, |_, cx| cx.notify());
            cx.run_until_parked();
        }
        tooltips.read_with(cx, |tooltips, _| assert!(tooltips.shown.is_none()));
    }
}

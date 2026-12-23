use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{Context, IntoElement, Pixels, Render, Task, Window, div, prelude::*, px};

use super::Toast;

pub(super) const WIDTH: f32 = 350.;
const WINDOW_GAP: f32 = 32.;
const TOP: f32 = 10.;
const OPENS_AFTER: Duration = Duration::from_millis(180);
const FOLDS_AFTER: Duration = Duration::from_millis(3600);

pub(super) struct ShownToast {
    pub(super) id: usize,
    pub(super) toast: Toast,
    pub(super) body_height: Rc<Cell<Pixels>>,
    course: Option<Task<()>>,
}

#[derive(Default)]
pub struct ToastStack {
    toasts: Vec<ShownToast>,
    next_id: usize,
    open: Option<usize>,
    hovered: Option<usize>,
}

impl ToastStack {
    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }

    pub(super) fn is_open(&self, id: usize) -> bool {
        self.open == Some(id)
    }

    pub(super) fn push(&mut self, toast: Toast, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        if toast.key.is_some() {
            self.toasts.retain(|shown| shown.toast.key != toast.key);
            self.forget_hidden(cx);
        }
        let course = self
            .hovered
            .is_none()
            .then(|| Self::run_course(id, toast.duration, cx));
        self.toasts.push(ShownToast {
            id,
            toast,
            body_height: Rc::default(),
            course,
        });
        if self.hovered.is_none() {
            self.open = None;
        }
        cx.notify();
    }

    fn run_course(id: usize, duration: Duration, cx: &Context<Self>) -> Task<()> {
        let opens = OPENS_AFTER.min(duration);
        let folds = FOLDS_AFTER.min(duration);
        cx.spawn(async move |stack, cx| {
            cx.background_executor().timer(opens).await;
            let _ = stack.update(cx, |stack, cx| stack.unfold(id, cx));
            cx.background_executor().timer(folds - opens).await;
            let _ = stack.update(cx, |stack, cx| stack.fold(id, cx));
            cx.background_executor().timer(duration - folds).await;
            let _ = stack.update(cx, |stack, cx| stack.remove(id, cx));
        })
    }

    fn unfold(&mut self, id: usize, cx: &mut Context<Self>) {
        if self.toasts.last().is_some_and(|newest| newest.id == id) {
            self.open = Some(id);
            cx.notify();
        }
    }

    fn fold(&mut self, id: usize, cx: &mut Context<Self>) {
        if self.is_open(id) {
            self.open = None;
            cx.notify();
        }
    }

    pub(super) fn hover(&mut self, id: usize, is_over: bool, cx: &mut Context<Self>) {
        if is_over {
            self.hovered = Some(id);
            self.open = Some(id);
            for shown in &mut self.toasts {
                shown.course = None;
            }
        } else if self.hovered == Some(id) {
            self.leave(cx);
        }
        cx.notify();
    }

    fn leave(&mut self, cx: &Context<Self>) {
        self.hovered = None;
        self.open = None;
        for shown in &mut self.toasts {
            let (id, duration) = (shown.id, shown.toast.duration);
            shown.course = Some(cx.spawn(async move |stack, cx| {
                cx.background_executor().timer(duration).await;
                let _ = stack.update(cx, |stack, cx| stack.remove(id, cx));
            }));
        }
    }

    fn forget_hidden(&mut self, cx: &Context<Self>) {
        let is_gone = |id| self.toasts.iter().all(|shown| shown.id != id);
        if self.hovered.is_some_and(is_gone) {
            self.leave(cx);
        }
    }

    pub(super) fn remove(&mut self, id: usize, cx: &mut Context<Self>) {
        self.toasts.retain(|shown| shown.id != id);
        self.forget_hidden(cx);
        cx.notify();
    }
}

impl Render for ToastStack {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let room = (window.viewport_size().width - px(WINDOW_GAP)).min(px(WIDTH));
        let toasts: Vec<_> = self
            .toasts
            .iter()
            .rev()
            .map(|shown| self.render_toast(shown, room, window, cx))
            .collect();
        div()
            .absolute()
            .top(px(TOP))
            .left_0()
            .right_0()
            .flex()
            .justify_center()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap(px(8.))
                    .max_w(room)
                    .children(toasts),
            )
    }
}

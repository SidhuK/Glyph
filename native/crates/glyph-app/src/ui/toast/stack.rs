use gpui::{
    Animation, AnimationExt as _, Context, FontWeight, IntoElement, Render, Role, Task, Window,
    div, prelude::*, px,
};

use super::{Toast, tab};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade, motion},
    ui::{FocusRing as _, Icon, Named as _, text_width},
};

pub(super) const WIDTH: f32 = 350.;
pub(super) const RADIUS: f32 = 14.;
const BESIDE_TITLE: f32 = 78.;
const WINDOW_GAP: f32 = 32.;
const TOP: f32 = 10.;
const RISE: f32 = 12.;

struct ShownToast {
    id: usize,
    toast: Toast,
    _expiry: Option<Task<()>>,
}

#[derive(Default)]
pub struct ToastStack {
    toasts: Vec<ShownToast>,
    next_id: usize,
}

impl ToastStack {
    pub fn is_empty(&self) -> bool {
        self.toasts.is_empty()
    }

    pub(super) fn dismiss(&mut self, key: &str, cx: &mut Context<Self>) {
        self.toasts
            .retain(|shown| shown.toast.key.as_deref() != Some(key));
        cx.notify();
    }

    pub(super) fn push(&mut self, toast: Toast, cx: &mut Context<Self>) {
        let id = self.next_id;
        self.next_id += 1;
        if toast.key.is_some() {
            self.toasts.retain(|shown| shown.toast.key != toast.key);
        }
        let expiry = toast.duration.map(|duration| {
            cx.spawn(async move |stack, cx| {
                cx.background_executor().timer(duration).await;
                let _ = stack.update(cx, |stack, cx| stack.remove(id, cx));
            })
        });
        self.toasts.push(ShownToast {
            id,
            toast,
            _expiry: expiry,
        });
        cx.notify();
    }

    fn remove(&mut self, id: usize, cx: &mut Context<Self>) {
        self.toasts.retain(|shown| shown.id != id);
        cx.notify();
    }

    fn render_toast(
        &self,
        shown: &ShownToast,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = &theme.colors;
        let toast = &shown.toast;
        let (id, tone) = (shown.id, toast.kind.color(theme));
        let muted = colors.toast_muted;
        let (text, hover) = (colors.toast_text, fade(colors.toast_text, 10.));
        let detailed = toast.description.is_some() || toast.action.is_some();
        let title_size = theme.scale.text.sm;
        let title = text_width(&toast.title, title_size, FontWeight::SEMIBOLD, window, cx);
        let is_tab = detailed && tab::fits(title + px(BESIDE_TITLE));
        div()
            .id(("toast", id))
            .named(Role::Status, toast.title.clone())
            .aria_description(toast.description.clone().unwrap_or_default())
            .occlude()
            .flex()
            .flex_col()
            .max_w(px(WIDTH))
            .when(detailed, |surface| surface.w(px(WIDTH)))
            .items_center()
            .when(!is_tab, |surface| {
                surface.rounded(px(RADIUS)).bg(colors.toast_fill)
            })
            .child(
                div()
                    .flex()
                    .h(px(40.))
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .max_w_full()
                    .when(is_tab, |header| {
                        header
                            .relative()
                            .rounded_t(px(RADIUS))
                            .bg(colors.toast_fill)
                            .child(tab::fillets(colors.toast_fill))
                    })
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .size(px(24.))
                            .items_center()
                            .justify_center()
                            .rounded(px(12.))
                            .bg(fade(tone, 16.))
                            .child(
                                Icon::new(toast.kind.icon())
                                    .stroke(2.)
                                    .size(px(16.))
                                    .color(tone),
                            ),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(title_size)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text)
                            .child(toast.title.clone()),
                    )
                    .child(
                        div()
                            .id("dismiss")
                            .named_button(t!("commandPalette.footer.dismiss"))
                            .tab_index(0)
                            .inner_focus_ring(cx)
                            .flex()
                            .flex_none()
                            .size(px(18.))
                            .items_center()
                            .justify_center()
                            .rounded(px(9.))
                            .text_color(muted)
                            .hover(move |style| style.bg(hover).text_color(text))
                            .child(Icon::new(IconName::Cancel01Icon).stroke(2.).size(px(11.)))
                            .on_click(cx.listener(move |stack, _, _, cx| stack.remove(id, cx))),
                    ),
            )
            .when(detailed, |surface| {
                surface.child(
                    div()
                        .flex()
                        .flex_col()
                        .w_full()
                        .gap(px(12.))
                        .p(px(16.))
                        .when(is_tab, |body| {
                            body.rounded(px(RADIUS)).bg(colors.toast_fill)
                        })
                        .when(!is_tab, |body| body.pt_0())
                        .text_size(theme.scale.text.sm)
                        .line_height(theme.scale.text.sm * 1.35)
                        .text_color(muted)
                        .children(toast.description.clone())
                        .children(toast.action.clone().map(|(label, run)| {
                            div()
                                .id("toast-action")
                                .named_button(label.clone())
                                .tab_index(0)
                                .inner_focus_ring(cx)
                                .flex()
                                .self_center()
                                .items_center()
                                .h(px(28.))
                                .text_color(text)
                                .underline()
                                .child(label)
                                .on_click(cx.listener(move |stack, _, window, cx| {
                                    stack.remove(id, cx);
                                    run(window, cx);
                                }))
                        })),
                )
            })
            .with_animation(
                ("toast-in", id),
                Animation::new(motion::SPRING_SMOOTH)
                    .with_easing(|progress| motion::Curve::SpringSmooth.sample(progress)),
                |surface, progress| {
                    surface
                        .opacity(progress.min(1.))
                        .mt(px(-RISE * (1. - progress)))
                },
            )
    }
}

impl Render for ToastStack {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let width = (window.viewport_size().width - px(WINDOW_GAP)).min(px(WIDTH));
        let toasts: Vec<_> = self
            .toasts
            .iter()
            .rev()
            .map(|shown| self.render_toast(shown, window, cx).into_any_element())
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
                    .max_w(width)
                    .children(toasts),
            )
    }
}

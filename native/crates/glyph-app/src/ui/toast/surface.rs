use std::time::Duration;

use gpui::{
    AnyElement, Context, FontWeight, IntoElement, Pixels, Role, Window, canvas, div, point,
    prelude::*, px,
};

use super::{
    Toast,
    stack::{PASSES, ShownToast, ToastStack},
    tab,
};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade, motion::Curve},
    ui::{
        FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _, animate, drift, glide,
        presence, text_width,
    },
};

pub(super) const RADIUS: f32 = 14.;
const BESIDE_TITLE: f32 = 78.;
const HEADER: f32 = 40.;
const RISE: f32 = 6.;
const PASS: (Duration, Curve) = (PASSES, Curve::SpringSnappy);
const UNFOLD: Duration = Duration::from_millis(600);

impl ToastStack {
    fn render_header(&self, id: usize, toast: &Toast, cx: &Context<Self>) -> gpui::Div {
        let theme = cx.theme();
        let colors = theme.colors;
        let tone = toast.kind.color(theme);
        let (text, hover) = (colors.toast_text, fade(colors.toast_text, 10.));
        let mark = div()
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
            );
        let title = div()
            .min_w_0()
            .truncate()
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(text)
            .child(toast.title.clone());
        let dismiss = div()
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
            .text_color(colors.toast_muted)
            .hover_fill(HoverFill::new(hover, px(9.)))
            .hover(move |style| style.text_color(text))
            .child(Icon::new(IconName::Cancel01Icon).stroke(2.).size(px(11.)))
            .on_click(cx.listener(move |stack, _, _, cx| stack.remove(id, cx)));
        div()
            .flex()
            .h(px(HEADER))
            .items_center()
            .justify_center()
            .gap(px(8.))
            .px(px(10.))
            .max_w_full()
            .child(mark)
            .child(title)
            .child(dismiss)
    }

    fn render_body(
        &self,
        shown: &ShownToast,
        (width, shade): (Pixels, f32),
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let (id, toast) = (shown.id, &shown.toast);
        let height = shown.body_height.clone();
        let stack = cx.entity().downgrade();
        let action = toast.action.clone().map(|(label, run)| {
            div()
                .id("toast-action")
                .named_button(label.clone())
                .tab_index(0)
                .inner_focus_ring(cx)
                .flex()
                .self_center()
                .items_center()
                .h(px(28.))
                .text_color(colors.toast_text)
                .underline()
                .child(label)
                .on_click(cx.listener(move |stack, _, window, cx| {
                    stack.remove(id, cx);
                    run(window, cx);
                }))
        });
        div()
            .relative()
            .flex()
            .flex_none()
            .flex_col()
            .w(width)
            .gap(px(12.))
            .p(px(16.))
            .opacity(shade)
            .text_size(theme.scale.text.sm)
            .line_height(theme.scale.text.sm * 1.35)
            .text_color(colors.toast_muted)
            .child(
                canvas(
                    move |bounds, window, cx| {
                        if height.replace(bounds.size.height) != bounds.size.height {
                            window.defer(cx, move |_, cx| {
                                let _ = stack.update(cx, |_, cx| cx.notify());
                            });
                        }
                    },
                    |_, (), _, _| {},
                )
                .absolute()
                .inset_0(),
            )
            .children(toast.description.clone())
            .children(action)
    }

    pub(super) fn render_toast(
        &self,
        shown: &ShownToast,
        room: Pixels,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let (id, toast) = (shown.id, &shown.toast);
        let has_body = toast.description.is_some() || toast.action.is_some();
        let is_open = has_body && self.is_open(id);
        let curve = match is_open {
            true => Curve::SpringSnappy,
            false => Curve::SpringSmooth,
        };
        let unfolded = animate(
            format!("toast-{}-{id}", cx.entity_id()),
            f32::from(u8::from(is_open)),
            (UNFOLD, curve),
            window,
            cx,
        );
        let lane = ("toast-in", id);
        let here = presence(lane, !shown.is_leaving(), PASS, PASS, window, cx);
        let theme = cx.theme();
        let (fill, title_size) = (theme.colors.toast_fill, theme.scale.text.sm);
        let title = text_width(&toast.title, title_size, FontWeight::SEMIBOLD, window, cx);
        let closed = (title + px(BESIDE_TITLE)).min(room);
        let is_tab = tab::fits(closed);
        let width = closed + (room - closed) * unfolded.min(1.);
        let height = shown.body_height.get() * unfolded;
        let bottom = (px(RADIUS) - height).max(px(0.));
        let header = self
            .render_header(id, toast, cx)
            .relative()
            .rounded_t(px(RADIUS))
            .rounded_b(bottom)
            .bg(fill)
            .when(!is_tab, |header| header.w(width))
            .when(is_tab && unfolded > 0., |header| {
                header.child(tab::fillets(fill, height))
            });
        let body = (has_body && (is_open || unfolded > 0.)).then(|| {
            div()
                .flex()
                .items_start()
                .justify_center()
                .w(width)
                .h(height)
                .overflow_hidden()
                .rounded_b(px(RADIUS))
                .when(is_tab, |body| body.rounded_t(px(RADIUS)))
                .bg(fill)
                .child(
                    self.render_body(shown, (room, unfolded.clamp(0., 1.)), cx)
                        .into_any_element(),
                )
        });
        let is_leaving = shown.is_leaving();
        let surface = div()
            .id(("toast", id))
            .named(Role::Status, toast.title.clone())
            .aria_description(toast.description.clone().unwrap_or_default())
            .occlude()
            .flex()
            .flex_col()
            .items_center()
            .max_w(room)
            .on_hover(cx.listener(move |stack, is_over: &bool, _, cx| {
                stack.hover(id, *is_over, cx);
            }))
            .child(header)
            .children(body);
        let shift = point(px(0.), px(-RISE * (1. - here)));
        let surface = drift(surface, here, shift).leaving(is_leaving);
        let lane = div().flex().w(room).justify_center().child(surface);
        glide(("toast-lane", id), &self.area, PASS, lane)
            .only_when(self.is_making_room(cx))
            .into_any_element()
    }
}

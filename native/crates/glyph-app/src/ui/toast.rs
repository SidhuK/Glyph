use std::{rc::Rc, time::Duration};

use gpui::{
    Animation, AnimationExt as _, App, Context, FontWeight, Hsla, IntoElement, Render, SharedString,
    Task, Window, div, prelude::*, px,
};

use super::{Icon, layer::UiLayer};
use crate::{
    assets::IconName,
    theme::{ActiveTheme as _, Theme, color::fade, motion},
};

const DEFAULT_DURATION: Duration = Duration::from_millis(5200);
const WIDTH: f32 = 350.;
const WINDOW_GAP: f32 = 32.;
const TOP: f32 = 10.;
const RISE: f32 = 12.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ToastKind {
    Success,
    Error,
    Info,
    Warning,
    Action,
}

impl ToastKind {
    fn color(self, theme: &Theme) -> Hsla {
        let colors = &theme.colors;
        match self {
            Self::Success => colors.toast_success,
            Self::Error => colors.toast_error,
            Self::Info => colors.toast_info,
            Self::Warning => colors.toast_warning,
            Self::Action => colors.toast_action,
        }
    }

    const fn icon(self) -> IconName {
        match self {
            Self::Success => IconName::Tick02Icon,
            Self::Error => IconName::Cancel01Icon,
            Self::Info => IconName::InformationCircleIcon,
            Self::Warning => IconName::Alert02Icon,
            Self::Action => IconName::ArrowRight01Icon,
        }
    }
}

type ActionHandler = Rc<dyn Fn(&mut Window, &mut App)>;

#[derive(Clone)]
pub struct Toast {
    kind: ToastKind,
    title: SharedString,
    description: Option<SharedString>,
    action: Option<(SharedString, ActionHandler)>,
    duration: Option<Duration>,
    key: Option<SharedString>,
}

impl Toast {
    pub fn new(kind: ToastKind, title: impl Into<SharedString>) -> Self {
        Self {
            kind,
            title: title.into(),
            description: None,
            action: None,
            duration: Some(DEFAULT_DURATION),
            key: None,
        }
    }

    pub fn success(title: impl Into<SharedString>) -> Self {
        Self::new(ToastKind::Success, title)
    }

    pub fn error(title: impl Into<SharedString>) -> Self {
        Self::new(ToastKind::Error, title)
    }

    pub fn info(title: impl Into<SharedString>) -> Self {
        Self::new(ToastKind::Info, title)
    }

    pub fn warning(title: impl Into<SharedString>) -> Self {
        Self::new(ToastKind::Warning, title)
    }

    pub fn description(mut self, description: impl Into<SharedString>) -> Self {
        self.description = Some(description.into());
        self
    }

    pub fn action(
        mut self,
        label: impl Into<SharedString>,
        run: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.action = Some((label.into(), Rc::new(run)));
        self
    }

    pub fn duration(mut self, duration: Duration) -> Self {
        self.duration = Some(duration);
        self
    }

    pub fn persistent(mut self) -> Self {
        self.duration = None;
        self
    }

    pub fn key(mut self, key: impl Into<SharedString>) -> Self {
        self.key = Some(key.into());
        self
    }

    pub fn show(self, window: &mut Window, cx: &mut App) {
        match UiLayer::toasts(window, cx) {
            Some(stack) => stack.update(cx, |stack, cx| stack.push(self, cx)),
            None => tracing::error!(title = %self.title, "toasts need a window with the ui layer"),
        }
    }
}

pub fn dismiss_toast(key: &str, window: &mut Window, cx: &mut App) {
    if let Some(stack) = UiLayer::toasts(window, cx) {
        stack.update(cx, |stack, cx| {
            stack.toasts.retain(|shown| shown.toast.key.as_deref() != Some(key));
            cx.notify();
        });
    }
}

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

    fn push(&mut self, toast: Toast, cx: &mut Context<Self>) {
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

    fn render_toast(&self, shown: &ShownToast, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = &theme.colors;
        let toast = &shown.toast;
        let (id, tone) = (shown.id, toast.kind.color(theme));
        let muted = colors.toast_muted;
        let (text, hover) = (colors.toast_text, fade(colors.toast_text, 10.));
        let detailed = toast.description.is_some() || toast.action.is_some();
        div()
            .id(("toast", id))
            .occlude()
            .flex()
            .flex_col()
            .max_w(px(WIDTH))
            .when(detailed, |surface| surface.w(px(WIDTH)))
            .rounded(px(14.))
            .bg(colors.toast_fill)
            .child(
                div()
                    .flex()
                    .h(px(40.))
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .px(px(10.))
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .size(px(24.))
                            .items_center()
                            .justify_center()
                            .rounded(px(12.))
                            .bg(fade(tone, 16.))
                            .child(Icon::new(toast.kind.icon()).stroke(2.).size(px(16.)).color(tone)),
                    )
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .text_size(theme.scale.text.sm)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(text)
                            .child(toast.title.clone()),
                    )
                    .child(
                        div()
                            .id("dismiss")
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
                        .gap(px(8.))
                        .px(px(16.))
                        .pb(px(14.))
                        .text_size(theme.scale.text.sm)
                        .line_height(theme.scale.text.sm * 1.35)
                        .text_color(muted)
                        .children(toast.description.clone())
                        .children(toast.action.clone().map(|(label, run)| {
                            div()
                                .id("toast-action")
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
                    surface.opacity(progress.min(1.)).mt(px(-RISE * (1. - progress)))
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
            .map(|shown| self.render_toast(shown, cx).into_any_element())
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

pub fn report_error(title: impl Into<SharedString>, error: &dyn std::fmt::Display, window: &mut Window, cx: &mut App) {
    let title = title.into();
    tracing::error!(%error, %title, "action failed");
    Toast::error(title).description(error.to_string()).show(window, cx);
}

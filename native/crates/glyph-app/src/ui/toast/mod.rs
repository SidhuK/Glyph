use std::{rc::Rc, time::Duration};

use gpui::{App, Hsla, SharedString, Window};

mod stack;
mod tab;

pub use stack::ToastStack;

use super::layer::UiLayer;
use crate::{assets::IconName, theme::Theme};

const DEFAULT_DURATION: Duration = Duration::from_millis(5200);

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
            stack.dismiss(key, cx);
        });
    }
}

pub fn report_error(
    title: impl Into<SharedString>,
    error: &dyn std::fmt::Display,
    window: &mut Window,
    cx: &mut App,
) {
    let title = title.into();
    tracing::error!(%error, %title, "action failed");
    let key = format!("{title}\n{error}");
    Toast::error(title)
        .description(error.to_string())
        .key(key)
        .show(window, cx);
}

use gpui::{
    App, AppContext as _, Bounds, Context, DispatchPhase, Entity, IntoElement, MouseDownEvent,
    ParentElement as _, Pixels, Render, ScrollEvent, Styled as _, Window, canvas, div,
};
use gpui_base::{Root, RootPlugin, TooltipDefaults, TooltipOverlay};

use super::{
    hint::{SHOW_DELAY, WARM_PERIOD},
    menu::ContextMenuHost,
    toast::ToastStack,
};

pub struct UiLayer {
    tooltips: Entity<TooltipOverlay>,
    toasts: Entity<ToastStack>,
    context_menu: Entity<ContextMenuHost>,
}

pub(super) fn init(cx: &mut App) {
    TooltipDefaults::new()
        .with_show_delay(SHOW_DELAY)
        .with_grace_period(WARM_PERIOD)
        .install(cx);
    Root::register_plugin::<UiLayer>(cx, UiLayer::new);
}

impl UiLayer {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            tooltips: cx.new(|_| TooltipOverlay::new()),
            toasts: cx.new(|_| ToastStack::default()),
            context_menu: cx.new(|_| ContextMenuHost::default()),
        }
    }

    fn of(window: &Window, cx: &App) -> Option<Entity<Self>> {
        window.root::<Root>().flatten()?.read(cx).plugin::<Self>()
    }

    pub(super) fn tooltips(window: &Window, cx: &App) -> Option<Entity<TooltipOverlay>> {
        Some(Self::of(window, cx)?.read(cx).tooltips.clone())
    }

    pub(super) fn toasts(window: &Window, cx: &App) -> Option<Entity<ToastStack>> {
        Some(Self::of(window, cx)?.read(cx).toasts.clone())
    }

    pub(super) fn context_menu(window: &Window, cx: &App) -> Option<Entity<ContextMenuHost>> {
        Some(Self::of(window, cx)?.read(cx).context_menu.clone())
    }

    fn dismiss_hints(&self) -> impl IntoElement + use<> {
        let (pressed, scrolled) = (self.tooltips.clone(), self.tooltips.clone());
        canvas(
            |_: Bounds<Pixels>, _, _| {},
            move |_, _, window, _| {
                window.on_mouse_event(move |_: &MouseDownEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        pressed.update(cx, |tooltips, cx| tooltips.hide(cx));
                    }
                });
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        scrolled.update(cx, |tooltips, cx| tooltips.hide(cx));
                    }
                });
            },
        )
    }
}

impl RootPlugin for UiLayer {
    fn has_open_layers(&self, cx: &App) -> bool {
        !self.toasts.read(cx).is_empty() || self.context_menu.read(cx).is_open()
    }
}

impl Render for UiLayer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
            .absolute()
            .inset_0()
            .child(self.context_menu.clone())
            .child(self.toasts.clone())
            .child(self.tooltips.clone())
            .child(self.dismiss_hints())
    }
}

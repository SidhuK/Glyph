use gpui::{
    App, AppContext as _, Bounds, Context, DispatchPhase, Entity, IntoElement, MouseDownEvent,
    ParentElement as _, Pixels, Render, ScrollEvent, Styled as _, Window, canvas, div,
};
use gpui_base::{Root, RootPlugin};

use super::{homing::homing_layer, toast::ToastStack, tooltips::Tooltips};

#[cfg(not(target_os = "macos"))]
use super::menu::ContextMenuHost;

pub struct UiLayer {
    tooltips: Entity<Tooltips>,
    toasts: Entity<ToastStack>,
    #[cfg(not(target_os = "macos"))]
    context_menu: Entity<ContextMenuHost>,
}

pub(super) fn init(cx: &mut App) {
    Root::register_plugin::<UiLayer>(cx, UiLayer::new);
}

impl UiLayer {
    fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            tooltips: cx.new(|_| Tooltips::default()),
            toasts: cx.new(|_| ToastStack::default()),
            #[cfg(not(target_os = "macos"))]
            context_menu: cx.new(|_| ContextMenuHost::default()),
        }
    }

    fn of(window: &Window, cx: &App) -> Option<Entity<Self>> {
        window.root::<Root>().flatten()?.read(cx).plugin::<Self>()
    }

    pub(super) fn tooltips(window: &Window, cx: &App) -> Option<Entity<Tooltips>> {
        Some(Self::of(window, cx)?.read(cx).tooltips.clone())
    }

    pub(super) fn toasts(window: &Window, cx: &App) -> Option<Entity<ToastStack>> {
        Some(Self::of(window, cx)?.read(cx).toasts.clone())
    }

    #[cfg(not(target_os = "macos"))]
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
                        pressed.update(cx, |tooltips, cx| tooltips.dismiss(cx));
                    }
                });
                window.on_mouse_event(move |_: &ScrollEvent, phase, _, cx| {
                    if phase == DispatchPhase::Capture {
                        scrolled.update(cx, |tooltips, cx| tooltips.dismiss(cx));
                    }
                });
            },
        )
    }
}

impl RootPlugin for UiLayer {
    fn has_open_layers(&self, cx: &App) -> bool {
        #[cfg(not(target_os = "macos"))]
        if self.context_menu.read(cx).is_open() {
            return true;
        }
        !self.toasts.read(cx).is_empty()
    }
}

impl Render for UiLayer {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let layer = div().absolute().inset_0();
        #[cfg(not(target_os = "macos"))]
        let layer = layer.child(self.context_menu.clone());
        layer
            .child(homing_layer())
            .child(self.toasts.clone())
            .child(self.tooltips.clone())
            .child(self.dismiss_hints())
    }
}

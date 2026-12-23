use std::rc::Rc;

use gpui::{
    Anchor, App, AppContext as _, Context, Entity, Focusable as _, IntoElement, Pixels, Point,
    Render, WeakFocusHandle, Window, deferred, div, prelude::*, px,
};
use gpui_base::Positioner;

use super::{item::Menu, view::MenuView};

const MENU_PRIORITY: usize = 2;
const EDGE_MARGIN: f32 = 8.;

struct OpenMenu {
    view: Entity<MenuView>,
    position: Point<Pixels>,
    previous_focus: Option<WeakFocusHandle>,
}

#[derive(Default)]
pub struct ContextMenuHost {
    open: Option<OpenMenu>,
}

impl ContextMenuHost {
    pub fn is_open(&self) -> bool {
        self.open.is_some()
    }

    pub(super) fn show(
        &mut self,
        menu: Menu,
        position: Point<Pixels>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let host = cx.weak_entity();
        let dismiss = Rc::new(move |window: &mut Window, cx: &mut App| {
            if let Some(host) = host.upgrade() {
                host.update(cx, |host, cx| host.close(window, cx));
            }
        });
        let previous_focus = match self.open.take() {
            Some(open) => open.previous_focus,
            None => window.focused(cx).map(|focus| focus.downgrade()),
        };
        let view = cx.new(|cx| MenuView::new(menu, dismiss, cx));
        view.focus_handle(cx).focus(window, cx);
        window.prevent_default();
        self.open = Some(OpenMenu {
            view,
            position,
            previous_focus,
        });
        cx.notify();
    }

    fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(open) = self.open.take() else {
            return;
        };
        if let Some(focus) = open.previous_focus.and_then(|focus| focus.upgrade()) {
            focus.focus(window, cx);
        }
        cx.notify();
    }
}

impl Render for ContextMenuHost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div().size_full().children(self.open.as_ref().map(|open| {
            deferred(
                div()
                    .absolute()
                    .inset_0()
                    .occlude()
                    .on_any_mouse_down(cx.listener(|host, _, window, cx| host.close(window, cx)))
                    .child(
                        Positioner::corner(Anchor::TopLeft, open.position)
                            .margin(px(EDGE_MARGIN))
                            .child(
                                div()
                                    .on_any_mouse_down(|_, _, cx| cx.stop_propagation())
                                    .child(open.view.clone()),
                            ),
                    ),
            )
            .with_priority(MENU_PRIORITY)
        }))
    }
}

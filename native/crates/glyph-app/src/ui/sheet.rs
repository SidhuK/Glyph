use gpui::{App, Entity, Pixels, Render, Window, prelude::*};
use gpui_component::{
    WindowExt as _,
    dialog::{DialogEntrance, DialogId},
};

use crate::theme::ActiveTheme as _;

#[derive(Clone, Copy, Debug)]
pub struct SheetFrame {
    pub width: Pixels,
    pub top: Option<Pixels>,
}

pub fn open_sheet<V: Render>(
    view: &Entity<V>,
    window: &mut Window,
    cx: &mut App,
    frame: impl Fn(&Window, &App) -> SheetFrame + 'static,
    on_close: impl Fn(&mut Window, &mut App) + 'static,
) -> DialogId {
    let view = view.clone();
    let on_close = std::rc::Rc::new(on_close);
    window.open_dialog(cx, move |dialog, window, cx| {
        let frame = frame(window, cx);
        let theme = cx.theme();
        let on_close = on_close.clone();
        let dialog = dialog
            .entrance(DialogEntrance::FadeSlide)
            .close_button(false)
            .keyboard(false)
            .w(frame.width)
            .p_0()
            .border_0()
            .rounded(theme.radius.xl)
            .bg(theme.colors.floating_surface_bg)
            .shadow(theme.sheet_shadow())
            .on_ok(|_, _, _| false)
            .on_close(move |_, window, cx| on_close(window, cx))
            .child(view.clone());
        match frame.top {
            Some(top) => dialog.margin_top(top),
            None => dialog.centered(),
        }
    })
}

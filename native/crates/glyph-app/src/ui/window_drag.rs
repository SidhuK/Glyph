use gpui::{InteractiveElement, MouseButton, MouseDownEvent};

pub trait WindowDrag: InteractiveElement + Sized {
    fn drags_window(self) -> Self {
        self.on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
            if event.click_count == 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
    }

    fn keeps_window_still(self) -> Self {
        self.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
    }
}

impl<T: InteractiveElement> WindowDrag for T {}

use gpui::{Context, Entity, Focusable as _, Keystroke, Subscription, Window};
use gpui_component::input::InputState;

pub fn is_composing(key: &Keystroke) -> bool {
    key.is_ime_in_progress() && !matches!(key.key.as_str(), "enter" | "tab")
}

pub fn input_keys<V: 'static>(
    input: &Entity<InputState>,
    window: &Window,
    cx: &mut Context<V>,
    pressed: impl Fn(&mut V, &Keystroke, &mut Window, &mut Context<V>) -> bool + 'static,
) -> Subscription {
    let view = cx.entity().downgrade();
    let (handle, input) = (window.window_handle(), input.clone());
    cx.intercept_keystrokes(move |event, window, cx| {
        let key = &event.keystroke;
        if window.window_handle() != handle
            || is_composing(key)
            || !input.focus_handle(cx).is_focused(window)
        {
            return;
        }
        let Some(view) = view.upgrade() else {
            return;
        };
        if view.update(cx, |view, cx| pressed(view, key, window, cx)) {
            window.prevent_default();
            cx.stop_propagation();
        }
    })
}

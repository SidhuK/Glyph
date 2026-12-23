use gpui::{App, AppContext as _, Entity, SharedString, Window};

use super::InputState;
use crate::i18n::Language;

pub fn translated_input(
    placeholder: impl Fn() -> SharedString + 'static,
    window: &mut Window,
    cx: &mut App,
) -> Entity<InputState> {
    cx.new(|cx| {
        let input = InputState::new(window, cx).placeholder(placeholder());
        cx.observe_global_in::<Language>(window, move |input: &mut InputState, window, cx| {
            input.set_placeholder(placeholder(), window, cx);
        })
        .detach();
        input
    })
}

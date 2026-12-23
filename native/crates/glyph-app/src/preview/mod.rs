mod link_card;
mod side_peek;
#[cfg(test)]
mod tests;

use gpui::{App, AppContext as _, IntoElement, ParentElement as _, SharedString, Styled as _, div};

use self::side_peek::SidePeek;
use crate::{shell::register_side_peek, theme::ActiveTheme as _};

pub use self::link_card::LinkCard;

pub fn init(cx: &mut App) {
    register_side_peek(cx, |context, path, window, cx| {
        let context = context.clone();
        cx.new(|cx| SidePeek::new(context, path, window, cx))
    });
}

fn quiet(text: SharedString, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    div()
        .text_size(theme.scale.text.sm)
        .line_height(theme.scale.leading(theme.scale.text.sm, 1.3))
        .text_color(theme.colors.text_tertiary)
        .child(text)
}

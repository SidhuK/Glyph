use gpui::{
    Context, FontWeight, HighlightStyle, IntoElement, StyledText, Window, div, prelude::*, px,
};

use super::{AssistantView, Place};
use crate::{
    ai::orb::{Orb, OrbState},
    t,
    theme::ActiveTheme as _,
};

const TEXT_WIDTH: f32 = 280.;
const HINT_LEADING: f32 = 1.5;

fn without_tags(hint: &str) -> (String, std::ops::Range<usize>) {
    let parts = hint
        .split_once("<code>")
        .and_then(|(before, rest)| Some((before, rest.split_once("</code>")?)));
    match parts {
        Some((before, (code, after))) => (
            format!("{before}{code}{after}"),
            before.len()..before.len() + code.len(),
        ),
        None => (hint.to_owned(), 0..0),
    }
}

impl AssistantView {
    pub(super) fn empty_thread(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let has_draft =
            self.composer.read(cx).has_text(cx) && !self.assistant.read(cx).is_awaiting_reply();
        let width = match self.place {
            Place::Sidebar => px(TEXT_WIDTH),
            Place::Page => px(TEXT_WIDTH).max(theme.scale.px(TEXT_WIDTH)),
        };
        let (hint, code) = without_tags(&t!("ai.thread.emptyHint"));
        let code_style = HighlightStyle {
            color: Some(theme.colors.text_primary),
            ..HighlightStyle::default()
        };
        self.column(window)
            .debug_selector(|| "assistant-empty".into())
            .flex_1()
            .min_h_0()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .text_center()
            .children(has_draft.then(|| div().mb(px(10.)).child(Orb(OrbState::Shaping))))
            .child(
                div()
                    .max_w(width)
                    .text_size(theme.scale.text.md)
                    .line_height(theme.scale.leading(theme.scale.text.md, 1.5))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_primary)
                    .child(t!("ai.thread.emptyTitle")),
            )
            .child(
                div()
                    .mt(px(6.))
                    .max_w(width)
                    .text_size(theme.scale.text.sm)
                    .line_height(theme.scale.leading(theme.scale.text.sm, HINT_LEADING))
                    .text_color(theme.colors.text_secondary)
                    .child(StyledText::new(hint).with_highlights([(code, code_style)])),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::without_tags;

    #[test]
    fn the_hint_marks_its_key() {
        assert_eq!(
            without_tags("use <code>@</code> now"),
            ("use @ now".into(), 4..5)
        );
        assert_eq!(without_tags("plain"), ("plain".into(), 0..0));
    }
}

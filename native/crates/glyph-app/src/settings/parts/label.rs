use std::ops::Range;

use gpui::{
    App, FontWeight, HighlightStyle, IntoElement, RenderOnce, SharedString, StyledText, Window,
    div, prelude::*,
};

use crate::theme::ActiveTheme as _;

#[derive(IntoElement, Clone)]
pub(in crate::settings) struct Label {
    text: SharedString,
    marked: Option<Range<usize>>,
}

fn first_match(text: &str, tokens: &[String]) -> Range<usize> {
    let lowered = text.to_lowercase();
    let is_aligned = lowered.len() == text.len();
    let found = tokens.iter().find_map(|token| {
        let start = lowered.find(token.as_str())?;
        Some(start..start + token.len())
    });
    found
        .filter(|range| is_aligned && text.get(range.clone()).is_some())
        .unwrap_or(0..text.len())
}

impl Label {
    pub fn new(text: impl Into<SharedString>) -> Self {
        Self {
            text: text.into(),
            marked: None,
        }
    }

    pub fn text(&self) -> SharedString {
        self.text.clone()
    }

    pub fn matching(mut self, tokens: &[String]) -> Self {
        self.marked = Some(first_match(&self.text, tokens));
        self
    }
}

impl<T: Into<SharedString>> From<T> for Label {
    fn from(text: T) -> Self {
        Self::new(text)
    }
}

impl Label {
    pub(super) fn highlighted(self, cx: &App) -> StyledText {
        let theme = cx.theme();
        let mark = HighlightStyle {
            color: Some(theme.colors.interactive_accent),
            font_weight: Some(FontWeight::MEDIUM),
            ..HighlightStyle::default()
        };
        let marks = self.marked.map(|range| (range, mark));
        StyledText::new(self.text).with_highlights(marks)
    }
}

impl RenderOnce for Label {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        div()
            .text_size(theme.scale.text.sm)
            .line_height(theme.scale.leading(theme.scale.text.sm, 1.35))
            .text_color(theme.colors.text_primary)
            .child(self.highlighted(cx))
    }
}

pub(in crate::settings) fn help_text(help: impl IntoElement, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .text_size(theme.scale.text.xs)
        .line_height(theme.scale.leading(theme.scale.text.xs, 1.45))
        .text_color(theme.colors.text_tertiary)
        .child(help)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn marks_the_first_matching_word_or_the_whole_label() {
        let marked = |text: &str, token: &str| first_match(text, &[token.to_owned()]);
        assert_eq!(marked("Dark theme", "theme"), 5..10);
        assert_eq!(marked("Dark theme", "colour"), 0..10);
        assert_eq!(marked("İ theme", "theme"), 0.."İ theme".len());
    }
}

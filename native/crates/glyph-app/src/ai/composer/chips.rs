use glyph_core::{ai_chat::ContextKind, rel_path::basename};
use gpui::{IntoElement, SharedString, div, prelude::*, px};
use gpui_component::input::{InlineToken, InlineTokenContext};

use crate::ui::{HoverFill, HoverFilled as _};
use crate::{assets::IconName, t, theme::Theme, ui::Icon};

const LABEL_LENGTH: usize = 28;
const CHIP_ICON: f32 = 12.;

pub fn file_name(path: &str) -> &str {
    basename(path)
}

pub fn shortened(name: &str) -> SharedString {
    if name.chars().count() <= LABEL_LENGTH {
        return name.to_owned().into();
    }
    let start: String = name.chars().take(LABEL_LENGTH - 1).collect();
    format!("{start}…").into()
}

pub fn chip_id(kind: ContextKind, path: &str) -> SharedString {
    format!("{kind}:{path}").into()
}

pub fn context_of(id: &str) -> Option<(ContextKind, &str)> {
    let (kind, path) = id.split_once(':')?;
    Some((ContextKind::parse(kind)?, path))
}

pub fn token_of(kind: ContextKind, path: &str) -> InlineToken {
    let name = match (kind, path) {
        (ContextKind::Folder, "") => t!("ai.composer.space").to_string(),
        (ContextKind::Folder, _) => path.to_owned(),
        (ContextKind::File, _) => file_name(path).to_owned(),
    };
    let one_line = |text: &str| -> String {
        let shown = |letter: char| if letter.is_control() { ' ' } else { letter };
        text.chars().map(shown).collect()
    };
    let text = if path.is_empty() { &name } else { path };
    InlineToken::new(chip_id(kind, path), format!("@{}", one_line(text)))
        .with_label(shortened(&one_line(&name)))
}

pub fn chip(token: &InlineTokenContext, theme: &Theme) -> impl IntoElement + use<> {
    let colors = theme.colors;
    let kind = context_of(token.token().id()).map(|(kind, _)| kind);
    let icon = match kind {
        Some(ContextKind::Folder) => IconName::Folder01Icon,
        Some(ContextKind::File) | None => IconName::File,
    };
    let fill = if token.is_selected() {
        colors.bg_active
    } else {
        colors.bg_hover
    };
    div()
        .id("chip")
        .group("chip")
        .flex()
        .items_center()
        .gap(px(3.))
        .h(token.line_height())
        .max_w(token.available_width())
        .px(px(3.))
        .rounded(theme.radius.sm)
        .bg(fill)
        .text_color(colors.text_primary)
        .cursor_pointer()
        .hover_fill(HoverFill::new(colors.bg_active, theme.radius.sm))
        .child(
            Icon::new(icon)
                .size(px(CHIP_ICON))
                .color(colors.text_secondary),
        )
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(token.token().label().clone()),
        )
        .child(
            div()
                .flex_none()
                .text_color(colors.text_tertiary)
                .opacity(0.)
                .group_hover("chip", |style| style.opacity(1.))
                .child("×"),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chip_remembers_its_context() {
        let token = token_of(ContextKind::File, "Work/A: plan.md");
        assert_eq!(token.label(), "A: plan.md");
        assert_eq!(token.text(), "@Work/A: plan.md");
        let context = context_of(token.id());
        assert_eq!(context, Some((ContextKind::File, "Work/A: plan.md")));
        let space = token_of(ContextKind::Folder, "");
        assert_eq!(context_of(space.id()), Some((ContextKind::Folder, "")));
        assert_eq!(shortened(&"ä".repeat(40)).chars().count(), LABEL_LENGTH);
    }
}

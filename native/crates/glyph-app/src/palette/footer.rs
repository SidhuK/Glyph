use glyph_core::palette::{PaletteResultKind, PaletteScope, parse_palette_query};
use gpui::{App, Context, FontWeight, IntoElement, SharedString, div, prelude::*, px};

use super::{
    state::{Palette, is_choice, is_toggle},
    text::{enter_label, footer_label, group_label},
    view::FOOTER_HEIGHT,
};
use crate::theme::ActiveTheme as _;

const SCOPES: [(&str, PaletteResultKind); 2] = [
    (">", PaletteResultKind::Command),
    ("#", PaletteResultKind::Tag),
];

const MODIFIERS: [char; 4] = ['⌘', '⌃', '⌥', '⇧'];
const KEY_GAP: f32 = 2.;

type FooterHint = (&'static str, SharedString);

pub(super) fn keycap(keys: impl Into<SharedString>, cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h(px(18.))
        .min_w(px(18.))
        .px(px(4.))
        .border_1()
        .border_color(theme.colors.border_default)
        .rounded(theme.radius.sm)
        .text_color(theme.colors.text_tertiary)
        .text_size(theme.scale.text.xs2)
        .line_height(theme.scale.text.xs2)
        .font_weight(FontWeight::MEDIUM)
        .gap(px(KEY_GAP))
        .children(separate_keys(&keys.into()))
}

fn separate_keys(keys: &SharedString) -> Vec<SharedString> {
    if keys.starts_with(MODIFIERS) {
        let mut rest = keys.as_ref();
        let mut parts = Vec::new();
        while let Some(modifier) = rest.chars().next().filter(|key| MODIFIERS.contains(key)) {
            parts.push(modifier.to_string().into());
            rest = &rest[modifier.len_utf8()..];
        }
        parts.push(rest.to_owned().into());
        parts
    } else {
        vec![keys.clone()]
    }
}

fn hint_view((keys, label): FooterHint, cx: &App) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(6.))
        .child(keycap(keys, cx))
        .child(label)
}

fn bar(cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(16.))
        .h(px(FOOTER_HEIGHT))
        .px(px(18.))
        .border_t_1()
        .border_color(theme.colors.border_light)
        .text_color(theme.colors.text_tertiary)
        .text_size(theme.scale.text.xs)
        .line_height(theme.scale.text.xs)
}

pub(super) fn editor_footer(picks_from_list: bool, cx: &App) -> impl IntoElement + use<> {
    let mut hints = Vec::new();
    if picks_from_list {
        hints.push(("↑↓", footer_label("choose")));
        hints.push(("↩", footer_label("apply")));
    }
    hints.push(("esc", footer_label("back")));
    bar(cx).children(hints.into_iter().map(|hint| hint_view(hint, cx)))
}

impl Palette {
    fn hints(&self, cx: &App) -> Vec<FooterHint> {
        let result = self.selected_result().filter(|_| !self.is_secret(cx));
        let mut hints = vec![("↑↓", footer_label("navigate"))];
        if result.is_some_and(is_choice) {
            hints.push(("←→", footer_label("change")));
            hints.push(("↩", footer_label("options")));
        } else if result.is_some_and(is_toggle) {
            hints.push(("↩", footer_label("toggle")));
        } else {
            let label = match enter_label(result) {
                "open" if self.is_quick() => "openInGlyph",
                label => label,
            };
            hints.push(("↩", footer_label(label)));
        }
        let query = self.query(cx);
        if !self.prefix.is_empty() && self.typed_text(cx).is_empty() {
            hints.push(("⌫", footer_label("allResults")));
        }
        let escape = if self.is_quick() {
            "dismiss"
        } else if !query.is_empty() {
            "clear"
        } else if self.moves().is_some() {
            "cancel"
        } else {
            "close"
        };
        hints.push(("esc", footer_label(escape)));
        hints
    }

    pub(super) fn footer(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_scoped = parse_palette_query(&self.query(cx)).scope != PaletteScope::All;
        let shows_scopes = !self.is_quick() && !is_scoped && self.moves().is_none();
        let hints: Vec<_> = self
            .hints(cx)
            .into_iter()
            .map(|hint| hint_view(hint, cx))
            .collect();
        let scopes: Vec<_> = SCOPES
            .iter()
            .filter(|_| shows_scopes)
            .map(|(prefix, kind)| hint_view((prefix, group_label(*kind)), cx))
            .collect();
        bar(cx).children(hints).child(
            div()
                .flex()
                .min_w_0()
                .items_center()
                .gap(px(12.))
                .ml_auto()
                .overflow_hidden()
                .children(scopes),
        )
    }
}

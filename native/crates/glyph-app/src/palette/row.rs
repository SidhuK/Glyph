use std::ops::Range;

use glyph_core::palette::{
    PaletteResult, PaletteResultKind, PaletteTarget, label_matches, snippet_parts,
};
use gpui::{
    AnyElement, App, Context, FontWeight, HighlightStyle, IntoElement, MouseButton, Role,
    SharedString, StyledText, Window, div, prelude::*, px, relative,
};

use super::{
    PaletteLaunch,
    catalog::shortcut_keys,
    footer::keycap,
    setting_icons::setting_icon,
    state::{Palette, is_choice},
    view::{line_height, meta_line_height},
};
use crate::{
    assets::IconName,
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
        motion::Curve,
    },
    ui::{HoverFill, HoverFilled as _, Icon, Named as _, animate},
};

const DISABLED_OPACITY: f32 = 0.52;
const TOGGLE_MOTION: std::time::Duration = std::time::Duration::from_millis(120);
const LEAD_HANG: f32 = 0.62;

fn icon_of(result: &PaletteResult) -> IconName {
    match &result.target {
        PaletteTarget::Command(_) => IconName::CommandIcon,
        PaletteTarget::Setting(id) => setting_icon(id),
        PaletteTarget::Folder(_) | PaletteTarget::MoveTo(_) => IconName::Folder01Icon,
        PaletteTarget::Tag(_) => IconName::Tag01Icon,
        PaletteTarget::Person(_) => IconName::UserIcon,
        PaletteTarget::Database(_) => IconName::TableIcon,
        PaletteTarget::Template(_) => IconName::Layout01Icon,
        PaletteTarget::CreateNote(_) => IconName::FileAddIcon,
        PaletteTarget::CreateFolder => IconName::FolderAddIcon,
        PaletteTarget::AskAi(_) | PaletteTarget::SearchText(_) => IconName::Search01Icon,
        PaletteTarget::Tab(_) | PaletteTarget::Note(_) => IconName::File02Icon,
    }
}

fn marked(text: String, ranges: Vec<Range<usize>>, style: HighlightStyle) -> StyledText {
    StyledText::new(text).with_highlights(ranges.into_iter().map(|range| (range, style)))
}

fn separator(cx: &App) -> gpui::Div {
    let theme = cx.theme();
    div()
        .flex_none()
        .mx(px(6.))
        .text_size(theme.scale.text.xs)
        .text_color(theme.colors.text_tertiary)
        .child("·")
}

fn snippet(text: &str, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let mut shown = String::new();
    let mut ranges = Vec::new();
    for part in snippet_parts(text) {
        let start = shown.len();
        shown.push_str(&part.text.replace(['\n', '\t'], " "));
        if part.is_match {
            ranges.push(start..shown.len());
        }
    }
    let ink = HighlightStyle::color(theme.colors.text_primary);
    let size = theme.scale.text.xs;
    div()
        .mt(px(2.))
        .when(text.starts_with('…'), |line| line.ml(size * -LEAD_HANG))
        .text_size(size)
        .line_height(meta_line_height(theme))
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.colors.text_tertiary)
        .truncate()
        .child(marked(shown, ranges, ink))
}

fn toggle(id: &str, is_on: bool, window: &mut Window, cx: &mut App) -> impl IntoElement + use<> {
    let motion = (TOGGLE_MOTION, Curve::Ease);
    let id = SharedString::from(format!("palette-toggle-{id}"));
    let shift = animate(id, if is_on { 1. } else { 0. }, motion, window, cx);
    let theme = cx.theme();
    let colors = &theme.colors;
    let is_dark = theme.is_dark();
    let track = match (is_on, is_dark) {
        (true, _) => colors.accent_color,
        (false, true) => fade(colors.text_primary, 22.),
        (false, false) => fade(colors.text_primary, 20.),
    };
    let knob = match (is_on, is_dark) {
        (true, true) => colors.bg_primary,
        (false, true) => mix(colors.text_primary, 62., colors.bg_primary),
        (_, false) => colors.color_white,
    };
    div()
        .relative()
        .flex_none()
        .ml_auto()
        .w(px(26.))
        .h(px(16.))
        .rounded_full()
        .bg(track)
        .child(
            div()
                .absolute()
                .top(px(2.))
                .left(px(2. + 10. * shift))
                .size(px(12.))
                .rounded_full()
                .bg(knob)
                .shadow_xs(),
        )
}

impl Palette {
    fn trailing(&self, result: &PaletteResult, selected: bool, cx: &App) -> Option<AnyElement> {
        let theme = cx.theme();
        if result.open_tab.is_some() {
            let chip = div()
                .flex()
                .flex_none()
                .items_center()
                .h(px(20.))
                .ml_auto()
                .px(px(6.))
                .rounded(theme.radius.sm)
                .bg(theme.colors.bg_hover)
                .text_color(theme.colors.text_secondary)
                .text_size(theme.scale.text.xs2)
                .font_weight(FontWeight::MEDIUM)
                .child(t!("commandPalette.openTab"));
            return Some(chip.into_any_element());
        }
        if result.trailing.is_some() {
            return None;
        }
        let keys: SharedString = match &result.target {
            PaletteTarget::CreateNote(_) => {
                let mut results = self.results.iter();
                let has_matches = results.any(|result| result.kind != PaletteResultKind::Action);
                if has_matches { "⌘↩" } else { "↩" }.into()
            }
            PaletteTarget::AskAi(_) => "⇥".into(),
            _ => shortcut_keys(self.entry(result)?.runs()?, cx)?,
        };
        let is_quiet = self.launch != PaletteLaunch::Search
            && self.moves().is_none()
            && self.query(cx).trim().is_empty()
            && !selected;
        let cap = keycap(keys, cx).px(px(5.));
        (!is_quiet).then(|| div().flex_none().ml_auto().child(cap).into_any_element())
    }

    fn head(&self, result: &PaletteResult, query: &str, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let muted = theme.colors.text_tertiary;
        let ranges = match result.kind {
            PaletteResultKind::Action => Vec::new(),
            _ => label_matches(&result.label, query),
        };
        let strong = HighlightStyle {
            font_weight: Some(FontWeight::SEMIBOLD),
            ..HighlightStyle::default()
        };
        let detail = |text: SharedString| {
            div()
                .flex_none()
                .text_size(theme.scale.text.xs)
                .text_color(muted)
                .child(text)
        };
        let folder = result
            .description
            .clone()
            .filter(|folder| !folder.is_empty())
            .map(|folder| detail(folder.into()).max_w(relative(0.4)).truncate());
        let line = result.content.as_ref().and_then(|content| content.line);
        let line = line.map(|line| detail(t!("commandPalette.lineNumber", line = line)));
        let value = result
            .trailing
            .clone()
            .filter(|_| result.is_checked.is_none());
        let value = value.map(|value| match result.kind {
            PaletteResultKind::Tag => {
                let count: usize = value.parse().unwrap_or_default();
                t!("commandPalette.noteCount", count = count)
            }
            _ => value.into(),
        });
        let title = div()
            .min_w_0()
            .truncate()
            .child(marked(result.label.clone(), ranges, strong));
        let details = folder.into_iter().chain(line);
        div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(12.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .overflow_hidden()
                    .child(title)
                    .children(details.flat_map(|detail| [separator(cx), detail])),
            )
            .children(value.map(|value| {
                detail(value)
                    .ml_auto()
                    .max_w(relative(0.34))
                    .font_weight(FontWeight::MEDIUM)
                    .truncate()
                    .text_right()
            }))
            .when(is_choice(result), |head| {
                let chevron = Icon::new(IconName::ArrowRight01Icon)
                    .size(theme.scale.icon.sm)
                    .color(muted);
                head.child(div().flex_none().ml(px(-6.)).child(chevron))
            })
    }

    pub(super) fn row(
        &self,
        index: usize,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let result = &self.results[index];
        let selected = index == self.selected_index();
        let is_enabled = result.is_enabled;
        let icon = self
            .entry(result)
            .map_or_else(|| icon_of(result), |entry| entry.icon);
        let switch = result
            .is_checked
            .map(|on| toggle(&result.id, on, window, cx).into_any_element());
        let trailing = match switch {
            Some(switch) => Some(switch),
            None => self.trailing(result, selected, cx),
        };
        let theme = cx.theme();
        let line = line_height(theme);
        let content = result.content.as_ref();
        let two_lines = content.is_some();
        let hover = theme.colors.bg_hover;
        let glyph = div()
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(24.))
            .h(line)
            .child(
                Icon::new(icon)
                    .size(theme.scale.icon.md)
                    .color(theme.colors.text_secondary),
            );
        div()
            .id(("palette-row", index))
            .named(Role::ListBoxOption, result.label.clone())
            .aria_selected(selected)
            .when(selected, |row| row.aria_active_descendant())
            .flex()
            .w_full()
            .h_full()
            .items_center()
            .gap(px(12.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .line_height(line)
            .when(two_lines, |row| row.items_start().py(px(7.)))
            .when(!is_enabled, |row| row.opacity(DISABLED_OPACITY))
            .when(is_enabled && !selected, |row| {
                row.hover_fill(HoverFill::new(hover, theme.radius.md))
            })
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .items_center()
                    .when(two_lines, |main| main.items_start())
                    .gap(px(10.))
                    .child(glyph)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(self.head(result, query, cx))
                            .children(content.map(|content| snippet(&content.snippet, cx))),
                    ),
            )
            .children(trailing)
            .on_mouse_down(MouseButton::Left, |_, window, cx| {
                window.prevent_default();
                cx.stop_propagation();
            })
            .on_click(cx.listener(move |palette, _, window, cx| {
                palette.select(index, window, cx);
            }))
    }
}

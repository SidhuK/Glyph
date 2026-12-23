use glyph_core::note_text::{
    DiffBlock, DiffRowKind, DiffSegment, DiffSegmentKind, NoteDiff, NoteDiffRow,
};
use gpui::{
    AnyElement, Div, FontStyle, FontWeight, HighlightStyle, Hsla, IntoElement, Pixels,
    SharedString, StrikethroughStyle, StyledText, div, prelude::*, px, relative,
};

use super::inline::{InlineStyle, InlineText};
use crate::{
    t,
    theme::{
        Theme,
        color::{fade, mix},
    },
};

const TOP: Pixels = px(10.);
const BOTTOM: Pixels = px(80.);
const MARKER_COLUMN: Pixels = px(20.);
const DEPTH: f32 = 18.;

pub fn row_count(diff: &NoteDiff) -> usize {
    diff.rows.len() + 1
}

pub fn notice(text: SharedString, gutter: Pixels, theme: &Theme) -> Div {
    div()
        .px(gutter)
        .py(px(8.))
        .text_size(theme.scale.text.xs)
        .text_color(theme.colors.text_tertiary)
        .child(text)
}

pub fn change_row(diff: &NoteDiff, index: usize, gutter: Pixels, theme: &Theme) -> AnyElement {
    let is_last = index == diff.rows.len();
    let content = match index.checked_sub(1).and_then(|row| diff.rows.get(row)) {
        None => {
            let text = match (diff.created, diff.rows.is_empty()) {
                (true, _) => Some(t!("editor:infoSidebar.history.createdNote")),
                (false, true) => Some(t!("editor:infoSidebar.history.noChanges")),
                (false, false) => None,
            };
            div()
                .pt(TOP)
                .children(text.map(|text| notice(text, gutter, theme)))
        }
        Some(NoteDiffRow::Fold { count }) => fold(*count, gutter, theme),
        Some(NoteDiffRow::Line { kind, block, cells }) => {
            let kind = match diff.created {
                true => DiffRowKind::Context,
                false => *kind,
            };
            line(kind, block, cells, gutter, theme)
        }
    };
    div()
        .w_full()
        .child(content)
        .when(is_last, |row| row.pb(BOTTOM))
        .into_any_element()
}

fn fold(count: usize, gutter: Pixels, theme: &Theme) -> Div {
    let rule = || div().flex_1().h(px(1.)).bg(theme.colors.border_light);
    div()
        .flex()
        .items_center()
        .gap(px(10.))
        .px(gutter)
        .py(px(8.))
        .text_size(theme.scale.text.xs2)
        .text_color(theme.colors.text_tertiary)
        .whitespace_nowrap()
        .child(rule())
        .child(t!(
            "editor:infoSidebar.history.unchangedLines",
            count = count
        ))
        .child(rule())
}

fn highlight(style: InlineStyle, mark: DiffSegmentKind, theme: &Theme) -> HighlightStyle {
    let colors = theme.colors;
    let mut shown = HighlightStyle::default();
    match style {
        InlineStyle::Plain => {}
        InlineStyle::Code => shown.background_color = Some(colors.bg_tertiary),
        InlineStyle::Bold => shown.font_weight = Some(FontWeight::BOLD),
        InlineStyle::Emphasis => shown.font_style = Some(FontStyle::Italic),
        InlineStyle::Link => shown.color = Some(colors.accent_color),
    }
    match mark {
        DiffSegmentKind::Same => {}
        DiffSegmentKind::Add => {
            shown.background_color = Some(fade(colors.status_success_fg, 24.));
        }
        DiffSegmentKind::Delete => {
            shown.background_color = Some(fade(colors.status_danger_fg, 20.));
            shown.strikethrough = Some(strike(fade(colors.status_danger_fg, 60.)));
        }
    }
    shown
}

fn strike(color: Hsla) -> StrikethroughStyle {
    StrikethroughStyle {
        thickness: px(1.),
        color: Some(color),
    }
}

fn inline(segments: &[DiffSegment], kind: DiffRowKind, theme: &Theme) -> StyledText {
    let shown = InlineText::of(segments, kind == DiffRowKind::Change);
    let struck =
        (kind == DiffRowKind::Delete).then(|| strike(fade(theme.colors.status_danger_fg, 50.)));
    let highlights: Vec<_> = shown
        .runs
        .iter()
        .map(|run| {
            let mut style = highlight(run.style, run.mark, theme);
            style.strikethrough = style.strikethrough.or(struck);
            (run.range.clone(), style)
        })
        .collect();
    let code = shown
        .runs
        .iter()
        .filter(|run| run.style == InlineStyle::Code)
        .map(|run| (run.range.clone(), theme.fonts.mono.clone()));
    let code: Vec<_> = code.collect();
    StyledText::new(shown.text)
        .with_highlights(highlights)
        .with_font_family_overrides(code)
}

fn block_content(
    kind: DiffRowKind,
    block: &DiffBlock,
    cells: &[Vec<DiffSegment>],
    theme: &Theme,
) -> Div {
    let (colors, text) = (theme.colors, theme.scale.text);
    let content = div().flex_1().min_w_0();
    let first = cells.first().map(Vec::as_slice).unwrap_or_default();
    let words = || inline(first, kind, theme);
    match block {
        DiffBlock::Heading { level } => content
            .pt(px(6.))
            .text_size(if *level == 1 { text.xl } else { text.md })
            .font_weight(FontWeight::SEMIBOLD)
            .line_height(relative(1.35))
            .child(words()),
        DiffBlock::Item { marker, depth } => content
            .flex()
            .pl(px(DEPTH * *depth as f32))
            .child(
                div()
                    .flex_none()
                    .w(MARKER_COLUMN)
                    .text_color(colors.text_tertiary)
                    .child(marker.clone()),
            )
            .child(div().flex_1().min_w_0().child(words())),
        DiffBlock::Row => content
            .flex()
            .gap(px(12.))
            .py(px(3.))
            .border_b_1()
            .border_color(colors.border_light)
            .text_size(text.sm)
            .children(cells.iter().map(|cell| {
                let cell = inline(cell, kind, theme);
                div().flex_1().flex_basis(px(0.)).min_w_0().child(cell)
            })),
        DiffBlock::Quote => content
            .pl(px(12.))
            .border_l_2()
            .border_color(colors.border_default)
            .text_color(colors.text_secondary)
            .child(words()),
        DiffBlock::Code => content
            .font_family(theme.fonts.mono.clone())
            .text_size(text.xs)
            .child(InlineText::plain(first)),
        DiffBlock::Text => content.child(words()),
    }
}

fn line(
    kind: DiffRowKind,
    block: &DiffBlock,
    cells: &[Vec<DiffSegment>],
    gutter: Pixels,
    theme: &Theme,
) -> Div {
    let colors = theme.colors;
    let (mark, mark_color) = match kind {
        DiffRowKind::Add => ("+", mix(colors.status_success_fg, 82., colors.text_primary)),
        DiffRowKind::Delete => ("−", mix(colors.status_danger_fg, 70., colors.text_primary)),
        DiffRowKind::Change | DiffRowKind::Context => ("", colors.text_primary),
    };
    div()
        .flex()
        .py(px(2.))
        .pr(gutter)
        .line_height(relative(1.55))
        .map(|row| match kind {
            DiffRowKind::Add => row.bg(colors.status_success_bg),
            DiffRowKind::Delete => row.bg(colors.status_danger_bg).text_color(mark_color),
            DiffRowKind::Change | DiffRowKind::Context => row,
        })
        .child(
            div()
                .flex()
                .flex_none()
                .justify_end()
                .w(gutter)
                .pr(px(8.))
                .font_family(theme.fonts.mono.clone())
                .text_size(theme.scale.text.xs)
                .line_height(px(22.))
                .text_color(mark_color)
                .child(mark),
        )
        .child(block_content(kind, block, cells, theme))
}

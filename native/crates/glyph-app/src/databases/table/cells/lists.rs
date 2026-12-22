use glyph_core::note_properties::tags::{split_tag_path, tag_label};
use gpui::{
    AnyElement, App, Context, Div, Font, FontWeight, IntoElement, Pixels, SharedString, TextRun,
    Window, div, prelude::*, px,
};

use super::CellInput;
use crate::{
    databases::table::Table,
    t,
    theme::{ActiveTheme as _, TagTone, ring},
    ui::Hinted as _,
};

const DOTS: usize = 3;
const DOT: f32 = 8.;
const PILL_GAP: f32 = 4.;
const PILL_PADDING: f32 = 6.;
const PILL_HEIGHT: f32 = 20. / 14.;

fn fitting(widths: &[Pixels], count_width: impl Fn(usize) -> Pixels, available: Pixels) -> usize {
    let gap = px(PILL_GAP);
    let fits = |shown: &usize| {
        let shown_width = widths[..*shown]
            .iter()
            .fold(gap * (*shown as f32 - 1.), |total, width| total + *width);
        let rest = match widths.len() - shown {
            0 => px(0.),
            hidden => gap + count_width(hidden),
        };
        shown_width + rest <= available + px(0.5)
    };
    (1..=widths.len())
        .rev()
        .find(fits)
        .unwrap_or(widths.len().min(1))
}

fn pill(label: SharedString, cx: &App) -> Div {
    let theme = cx.theme();
    div()
        .flex()
        .min_w_0()
        .items_center()
        .h(theme.scale.text.base * PILL_HEIGHT)
        .px(px(PILL_PADDING))
        .rounded(theme.radius.sm)
        .bg(theme.colors.bg_tertiary)
        .text_size(theme.scale.text.xs2)
        .font_weight(FontWeight::MEDIUM)
        .text_color(theme.colors.text_secondary)
        .child(div().min_w_0().truncate().child(label))
}

fn pill_width(label: &str, window: &mut Window, cx: &App) -> Pixels {
    let theme = cx.theme();
    let run = TextRun {
        len: label.len(),
        font: Font {
            family: theme.fonts.ui.clone(),
            weight: FontWeight::MEDIUM,
            ..window.text_style().font()
        },
        color: theme.colors.text_secondary,
        background_color: None,
        underline: None,
        strikethrough: None,
    };
    let text = SharedString::from(label.replace('\n', " "));
    let line = window
        .text_system()
        .shape_line(text, theme.scale.text.xs2, &[run], None);
    line.width.ceil() + px(2. * PILL_PADDING)
}

impl Table {
    pub(super) fn render_tags(&self, input: &CellInput, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let surface = theme.colors.bg_primary;
        let parent_ink = surface.blend(theme.colors.text_placeholder);
        let size = theme.scale.text.xs2;
        let tags = &input.value.value_list;
        let dots = tags.iter().take(DOTS).enumerate().map(|(index, tag)| {
            div()
                .size(px(DOT))
                .rounded_full()
                .bg(TagTone::for_name(tag).base(theme))
                .shadow(vec![ring(1., surface)])
                .when(index > 0, |dot| dot.ml(px(-3.)))
        });
        let dots: Vec<_> = dots.collect();
        let mut names = String::new();
        let mut parents = Vec::new();
        for tag in tags {
            if !names.is_empty() {
                names.push_str(", ");
            }
            let (parent, leaf) = split_tag_path(tag);
            let start = names.len();
            names.push_str(parent);
            if !parent.is_empty() {
                parents.push((start..names.len(), parent_ink.into()));
            }
            names.push_str(leaf);
        }
        let labels: Vec<_> = tags.iter().map(|tag| tag_label(tag)).collect();
        let hint = match labels.is_empty() {
            true => t!("collections.cell.editTagsHint"),
            false => labels.join(", ").into(),
        };
        self.cell_button(input, cx)
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .text_size(size)
                    .font_weight(FontWeight::MEDIUM)
                    .child(div().flex().flex_none().children(dots))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .child(gpui::StyledText::new(names).with_highlights(parents)),
                    ),
            )
            .hinted(hint)
            .into_any_element()
    }

    pub(super) fn render_pills(
        &self,
        input: &CellInput,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let values = &input.value.value_list;
        let widths: Vec<_> = values
            .iter()
            .map(|value| pill_width(value, window, cx))
            .collect();
        let digits = pill_width("+0", window, cx);
        let digit = digits - pill_width("+", window, cx);
        let count_width = |hidden: usize| digits + digit * hidden.ilog10() as f32;
        let shown = fitting(&widths, count_width, input.column.inner_width());
        let hidden = values.len() - shown;
        let shown = values[..shown]
            .iter()
            .map(|value| pill(value.clone().into(), cx));
        let rest = (hidden > 0).then(|| pill(format!("+{hidden}").into(), cx).flex_none());
        let pills: Vec<_> = shown.chain(rest).collect();
        let hint = match values.is_empty() {
            true => t!("collections.cell.editHint"),
            false => values.join(", ").into(),
        };
        self.cell_button(input, cx)
            .gap(px(PILL_GAP))
            .children(pills)
            .hinted(hint)
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pills_fold_into_a_count_before_they_clip() {
        let widths = [px(40.), px(40.), px(40.)];
        let count = |_| px(20.);
        assert_eq!(fitting(&widths, count, px(128.)), 3);
        assert_eq!(fitting(&widths, count, px(127.)), 2);
        assert_eq!(fitting(&widths, count, px(100.)), 1);
        assert_eq!(fitting(&widths, count, px(10.)), 1);
        assert_eq!(fitting(&[], count, px(10.)), 0);
    }
}

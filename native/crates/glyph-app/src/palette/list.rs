use std::rc::Rc;

use glyph_core::palette::{PaletteResultKind, parse_palette_query};
use gpui::{
    AnyElement, Context, FontWeight, IntoElement, Pixels, Window, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, size, transparent_black,
};
use gpui_base::v_virtual_list;
use gpui_component::scroll::Scrollbar;

use super::{
    state::Palette,
    text::{group_label, scope_label},
    view::{SheetSize, line_height, meta_line_height},
};
use crate::{
    t,
    theme::{
        ActiveTheme as _, Theme,
        motion::{Curve, SPRING_SMOOTH},
    },
    ui::animate,
};

const GUTTER: f32 = 6.;
const FADE: f32 = 16.;
const ROW_HEIGHT: f32 = 36.;
const HINT_WRAPS_AFTER: usize = 90;

#[derive(Clone, Debug, PartialEq)]
enum Line {
    Gap(Pixels),
    Label(gpui::SharedString),
    Hint(gpui::SharedString),
    Row(usize),
}

impl Palette {
    fn empty_hint(&self, cx: &Context<Self>) -> gpui::SharedString {
        if self.is_quick() {
            return t!("quickSearch.noResults");
        }
        if self.sources.is_searching {
            return t!("commandPalette.searching");
        }
        let query = parse_palette_query(&self.query(cx));
        match scope_label(query.scope).filter(|_| self.moves().is_none()) {
            Some(scope) => t!("commandPalette.noScopedResults", scope = scope),
            None => t!("commandPalette.noResultsFor", query = query.text),
        }
    }

    fn lines(&self, cx: &Context<Self>) -> Vec<Line> {
        let mut results = self.results.iter();
        let only_actions = results.all(|result| result.kind == PaletteResultKind::Action);
        let mut lines = vec![Line::Gap(px(GUTTER))];
        let mut shown = None;
        for (index, result) in self.results.iter().enumerate() {
            let group = (result.kind, result.group.clone());
            if shown.as_ref() != Some(&group) {
                if only_actions {
                    lines.push(Line::Hint(self.empty_hint(cx)));
                } else {
                    let label = match &result.group {
                        Some(label) => label.clone().into(),
                        None => group_label(result.kind),
                    };
                    lines.push(Line::Label(label));
                }
                shown = Some(group);
            }
            lines.push(Line::Row(index));
        }
        lines.push(Line::Gap(px(FADE)));
        lines
    }

    fn line_size(&self, position: usize, line: &Line, theme: &Theme) -> Pixels {
        let meta = meta_line_height(theme);
        match line {
            Line::Gap(height) => *height,
            Line::Label(_) if position == 1 => px(6. + 4.) + meta,
            Line::Label(_) => px(12. + 4.) + meta,
            Line::Hint(text) if text.chars().count() > HINT_WRAPS_AFTER => px(16.) + meta * 2.,
            Line::Hint(_) => px(16.) + meta,
            Line::Row(index) if self.results[*index].content.is_some() => {
                px(7. + 2. + 7.) + line_height(theme) + meta
            }
            Line::Row(_) => px(ROW_HEIGHT).max(line_height(theme) + px(12.)),
        }
    }

    fn keep_selected_in_view(&mut self, top: Pixels, height: Pixels, viewport: Pixels) {
        if !std::mem::take(&mut self.scrolls_to_selected) {
            return;
        }
        let handle = self.scroll.base_handle();
        let scrolled = -handle.offset().y;
        let (first, last) = (top - px(GUTTER), top + height + px(FADE) - viewport);
        let next = if first < scrolled {
            first
        } else {
            scrolled.max(last)
        };
        if next != scrolled {
            handle.set_offset(point(px(0.), -next.max(px(0.))));
        }
    }

    pub(super) fn list(
        &mut self,
        sheet: &SheetSize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if self.results.is_empty() {
            let theme = cx.theme();
            return div()
                .py(px(20. + GUTTER))
                .px(px(16.))
                .text_center()
                .text_size(theme.scale.text.sm)
                .text_color(theme.colors.text_tertiary)
                .child(self.empty_hint(cx))
                .into_any_element();
        }
        let selected = self.selected_index();
        let lines = self.lines(cx);
        let heights: Vec<Pixels> = lines
            .iter()
            .enumerate()
            .map(|(position, line)| self.line_size(position, line, cx.theme()))
            .collect();
        let total = heights.iter().fold(px(0.), |total, height| total + *height);
        let viewport = match sheet.pane {
            Some(_) => sheet.list_height,
            None => total.min(sheet.list_height),
        };
        let position = lines.iter().position(|line| *line == Line::Row(selected));
        let position = position.unwrap_or_default();
        let top = heights[..position]
            .iter()
            .fold(px(0.), |top, height| top + *height);
        let height = heights[position];
        self.keep_selected_in_view(top, height, viewport);
        let glide = (SPRING_SMOOTH, Curve::SpringSmooth);
        let shown_top = animate("palette-highlight-top", f32::from(top), glide, window, cx);
        let shown_height = animate(
            "palette-highlight-height",
            f32::from(height),
            glide,
            window,
            cx,
        );
        let offset = self.scroll.base_handle().offset().y;
        let query = parse_palette_query(&self.query(cx)).text;
        let theme = cx.theme();
        let surface = theme.colors.floating_surface_bg;
        let highlight = div()
            .absolute()
            .top(px(shown_top) + offset)
            .left(px(GUTTER))
            .right(px(GUTTER))
            .h(px(shown_height))
            .rounded(theme.radius.md)
            .bg(theme.colors.bg_active);
        let fade = div()
            .absolute()
            .left_0()
            .right_0()
            .bottom_0()
            .h(px(FADE))
            .bg(linear_gradient(
                180.,
                linear_color_stop(surface.opacity(0.), 0.),
                linear_color_stop(surface, 1.),
            ));
        let sizes = Rc::new(heights.iter().map(|height| size(px(0.), *height)).collect());
        let list = v_virtual_list(
            cx.entity(),
            "palette-results",
            sizes,
            move |palette, range, window, cx| {
                range
                    .map(|position| {
                        let height = palette.line_size(position, &lines[position], cx.theme());
                        palette.line(&lines[position], height, &query, window, cx)
                    })
                    .collect::<Vec<_>>()
            },
        )
        .track_scroll(&self.scroll)
        .size_full();
        div()
            .relative()
            .h(viewport)
            .w_full()
            .overflow_hidden()
            .child(highlight)
            .child(list)
            .child(fade)
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .child(Scrollbar::vertical(&self.scroll)),
            )
            .into_any_element()
    }

    fn line(
        &self,
        line: &Line,
        height: Pixels,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme();
        let frame = div().w_full().px(px(GUTTER)).h(height);
        let note = |text: &gpui::SharedString| {
            div()
                .h_full()
                .px(px(12.))
                .text_size(theme.scale.text.xs)
                .line_height(meta_line_height(theme))
                .text_color(theme.colors.text_tertiary)
                .child(text.clone())
        };
        match line {
            Line::Gap(_) => frame.bg(transparent_black()).into_any_element(),
            Line::Label(label) => frame
                .child(
                    note(label)
                        .flex()
                        .flex_col()
                        .justify_end()
                        .pb(px(4.))
                        .font_weight(FontWeight::MEDIUM),
                )
                .into_any_element(),
            Line::Hint(hint) => frame.child(note(hint).pt(px(10.))).into_any_element(),
            Line::Row(index) => frame
                .child(self.row(*index, query, window, cx))
                .into_any_element(),
        }
    }
}

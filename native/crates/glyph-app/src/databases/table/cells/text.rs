use chrono::Datelike as _;
use glyph_core::dates::{
    format_date_text, format_date_time_text, localized::format_month_day, parse_display_date, today,
};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, Role, SharedString, div, prelude::*, px,
};

use super::CellInput;
use crate::{
    assets::IconName,
    databases::table::{Table, row::ROW},
    i18n::app_language,
    t,
    theme::{ActiveTheme as _, TextColor},
    ui::{FocusRing as _, Hinted as _, Icon, Named as _, appearance_glyph, one_line},
};

impl Table {
    fn date_hint(&self, input: &CellInput, cx: &App) -> Option<SharedString> {
        let text = input.value.value_text.as_deref()?;
        let context = self.collections.read(cx).context();
        let format = context.settings(cx).ui.date_display_format;
        let full = match input.value.kind.as_str() {
            "datetime" => format_date_time_text(text, format),
            _ => format_date_text(text, format),
        };
        Some(full.into()).filter(|full: &SharedString| !full.is_empty())
    }

    pub(super) fn render_text(&self, input: &CellInput, cx: &mut Context<Self>) -> AnyElement {
        let text = input.value.value_text.clone().unwrap_or_default();
        let is_date = matches!(input.value.kind.as_str(), "date" | "datetime");
        let (shown, hint) = match is_date {
            true => {
                let date = parse_display_date(&text);
                let short = date.map(|date| format_month_day(date, app_language(), today().year()));
                (short.unwrap_or(text), self.date_hint(input, cx))
            }
            false => (text, None),
        };
        let is_editable = input.column.column.is_editable();
        let hint = hint.or_else(|| is_editable.then(|| t!("collections.cell.editHint")));
        let theme = cx.theme();
        let (ink, size) = (theme.colors.text_tertiary, theme.scale.text.base);
        self.cell_button(input, cx)
            .text_size(size)
            .when(is_date, |cell| cell.text_color(ink))
            .child(div().min_w_0().truncate().child(one_line(&shown)))
            .children(self.render_receipt(input.row, &input.column.column, cx))
            .when_some(hint, |cell, hint| cell.hinted(hint))
            .into_any_element()
    }

    fn render_open_button(&self, input: &CellInput, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let path = input.row.note_path.clone();
        div()
            .absolute()
            .right_0()
            .top(px(7.))
            .invisible()
            .group_hover(ROW, |style| style.visible())
            .when(input.is_selected, |button| button.visible())
            .child(
                div()
                    .id("open-row")
                    .named(Role::Button, t!("collections.open"))
                    .flex()
                    .h(px(22.))
                    .items_center()
                    .gap(px(4.))
                    .pl(px(6.))
                    .pr(px(8.))
                    .rounded(theme.radius.md)
                    .border_1()
                    .border_color(colors.border_default)
                    .bg(colors.bg_primary)
                    .hover(move |style| {
                        style
                            .bg(colors.bg_primary.blend(colors.bg_hover))
                            .text_color(colors.text_primary)
                    })
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_secondary)
                    .tab_index(0)
                    .focus_ring(cx)
                    .child(Icon::new(IconName::ArrowUpRight01Icon).size(theme.scale.icon.xs))
                    .child(t!("collections.open"))
                    .on_click(cx.listener(move |table, _, _, cx| {
                        cx.stop_propagation();
                        table.open(&path, cx);
                    })),
            )
            .into_any_element()
    }

    pub(super) fn render_title(&self, input: &CellInput, cx: &mut Context<Self>) -> AnyElement {
        let files = self.collections.read(cx).context().files.clone();
        let appearance = files.read(cx).appearance(&input.row.note_path).cloned();
        let appearance = appearance.unwrap_or_default();
        let theme = cx.theme();
        let color = appearance.color.as_deref().and_then(TextColor::from_id);
        let color = color.map(|color| color.resolve(theme));
        let size = theme.scale.icon.md;
        let ink = color.unwrap_or(theme.colors.text_primary);
        let icon_ink = color.unwrap_or(theme.colors.text_tertiary);
        let icon = appearance.icon.as_deref().and_then(appearance_glyph);
        let main = self
            .cell_button(input, cx)
            .gap(px(8.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(ink)
            .children(icon.map(|icon| {
                div()
                    .flex_none()
                    .text_color(icon_ink)
                    .child(icon.size(size))
            }))
            .child(div().min_w_0().truncate().child(input.row.title.clone()))
            .children(self.render_receipt(input.row, &input.column.column, cx))
            .hinted(t!("collections.cell.renameNoteHint"));
        div()
            .relative()
            .flex()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(main)
            .child(self.render_open_button(input, cx))
            .into_any_element()
    }
}

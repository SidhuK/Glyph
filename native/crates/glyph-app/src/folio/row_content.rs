use std::sync::Arc;

use glyph_core::{
    folio::FolioItem,
    rel_path::{basename, display_name_from_path, split_editable_file_name},
    settings::FolioDetail,
};
use gpui::{AnyElement, App, Context, FontWeight, IntoElement, div, prelude::*, px};

use super::{
    pane::FolioPane,
    row::RowState,
    row_details::COVER_GAP,
    rows::{ROW_GAP, ROW_PADDING, TITLE_LINE},
    shape::RowShape,
};
use crate::{
    assets::IconName,
    sidebar::extension_badge,
    t,
    theme::ActiveTheme as _,
    ui::{Hinted as _, Icon, Status, StatusGlyph, TaskProgress, underlined_rename},
};

const TITLE_GAP: f32 = 7.;
const FILE_GAP: f32 = 8.;
const MORE_ROOM: f32 = 22.;

impl FolioPane {
    fn render_pin(&self, state: &RowState, cx: &App) -> Option<Icon> {
        let theme = cx.theme();
        state.is_pinned.then(|| {
            Icon::new(IconName::PinFilledIcon)
                .size(theme.scale.icon.sm)
                .color(theme.colors.interactive_accent)
        })
    }

    fn render_status(&self, status: Option<&String>, cx: &App) -> Option<impl IntoElement + use<>> {
        let is_shown = self.shows(FolioDetail::Status, cx);
        let value = status.filter(|value| is_shown && !value.trim().is_empty())?;
        let known = Status::from_value(value);
        let label = known.map_or_else(|| value.trim().to_owned().into(), Status::label);
        let color = self.rows.items.status_colors.of(value);
        Some(
            div()
                .id("folio-status")
                .flex_none()
                .hinted(label)
                .child(StatusGlyph::new(known).color(color).vivid()),
        )
    }

    pub(super) fn render_note(
        &mut self,
        item: &Arc<FolioItem>,
        state: &RowState,
        is_renaming: bool,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let details = self.render_details(item, state.shape, cx);
        let cover = self.render_cover(state, cx);
        let theme = cx.theme();
        let progress = state.extra.tasks.map(|(done, total)| {
            div()
                .flex()
                .flex_none()
                .size(theme.scale.icon.lg)
                .items_center()
                .justify_center()
                .when(state.is_hovered, |ring| ring.invisible())
                .child(TaskProgress::new(done, total))
        });
        let has_progress = progress.is_some();
        let name = match (&self.rename, is_renaming) {
            (Some(rename), true) => underlined_rename(&rename.input, cx).into_any_element(),
            _ => self.render_title(item, state, cx),
        };
        let top = div()
            .flex()
            .flex_none()
            .min_w_0()
            .items_center()
            .gap(px(TITLE_GAP))
            .when(state.is_hovered && !has_progress && !is_renaming, |top| {
                top.pr(px(MORE_ROOM))
            })
            .children(self.render_pin(state, cx))
            .children(self.render_status(item.status.as_ref(), cx))
            .child(name)
            .children(progress);
        div()
            .flex()
            .w_full()
            .map(|row| match state.shape {
                RowShape::Line => row.self_center(),
                _ => row.self_start().py(px(ROW_PADDING)),
            })
            .gap(px(COVER_GAP))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_w_0()
                    .gap(px(ROW_GAP))
                    .child(top)
                    .children(details),
            )
            .children(cover)
            .into_any_element()
    }

    fn render_title(&self, item: &FolioItem, state: &RowState, cx: &App) -> AnyElement {
        let theme = cx.theme();
        let name = match item.is_markdown {
            true => display_name_from_path(&item.note_path),
            false => split_editable_file_name(basename(&item.note_path)).0,
        };
        let title = match name {
            "" => t!("folio.untitled"),
            name => name.to_owned().into(),
        };
        div()
            .flex_1()
            .min_w_0()
            .truncate()
            .text_size(theme.scale.text.base)
            .font_weight(FontWeight::SEMIBOLD)
            .line_height((theme.scale.text.base * TITLE_LINE).floor())
            .text_color(state.tone.unwrap_or(theme.colors.text_primary))
            .child(title)
            .into_any_element()
    }

    pub(super) fn render_file(
        &self,
        item: &FolioItem,
        state: &RowState,
        is_renaming: bool,
        cx: &App,
    ) -> AnyElement {
        let extension = split_editable_file_name(basename(&item.note_path)).1;
        let extension = extension.strip_prefix('.').filter(|name| !name.is_empty());
        let name = match (&self.rename, is_renaming) {
            (Some(rename), true) => underlined_rename(&rename.input, cx).into_any_element(),
            _ => self.render_title(item, state, cx),
        };
        div()
            .flex()
            .size_full()
            .items_center()
            .gap(px(FILE_GAP))
            .when(state.is_hovered && !is_renaming, |line| {
                line.pr(px(MORE_ROOM))
            })
            .children(self.render_pin(state, cx))
            .child(name)
            .children(extension.map(|extension| extension_badge(extension, None, cx)))
            .into_any_element()
    }
}

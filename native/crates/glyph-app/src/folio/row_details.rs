use std::sync::Arc;

use glyph_core::{
    folio::FolioItem,
    rel_path::{basename, parent_dir},
    settings::FolioDetail,
};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, ObjectFit, Pixels, div, img, prelude::*, px,
    rems,
};

use super::{
    pane::FolioPane,
    row::RowState,
    rows::{CHIP_LINE, PREVIEW_LINE, PREVIEW_LINES, ROW_GAP},
    shape::RowShape,
};
use crate::{
    app::minute,
    assets::IconName,
    notes::NoteAge,
    theme::{ActiveTheme as _, Theme, color::fade},
    ui::{Glyph, HairlineTags, Hinted as _, Icon, appearance_glyph},
};

pub(super) const COVER_GAP: f32 = 12.;
const SHOWN_TAGS: usize = 2;
const META_GAP: f32 = 6.;
const META_LINE: f32 = 16.;

pub(super) fn cover_room(shape: RowShape, theme: &Theme) -> Pixels {
    theme.scale.rem * shape.cover_rems() + px(COVER_GAP)
}

impl FolioPane {
    fn render_age(&self, item: &FolioItem, cx: &App) -> impl IntoElement + use<> {
        let now = minute(cx).read(cx).now().timestamp_millis();
        let now = now.max(self.rows.items.read_at);
        let format = self.context.settings(cx).ui.date_display_format;
        let age = NoteAge::of(item.updated.as_deref(), now, format);
        div()
            .id("folio-age")
            .flex_none()
            .whitespace_nowrap()
            .child(age.label)
            .when_some(age.date, |label, date| label.hinted(date))
    }

    fn render_folder(&self, item: &FolioItem, cx: &App) -> Option<impl IntoElement + use<>> {
        let is_shown = self.shows(FolioDetail::Folder, cx);
        if !is_shown || !self.source.shows_folder_of(&item.note_path) {
            return None;
        }
        let is_leading = !self.shows(FolioDetail::Date, cx) && !self.shows(FolioDetail::Tags, cx);
        let folder = parent_dir(&item.note_path);
        let appearance = self.context.files.read(cx).appearance(folder);
        let icon: Glyph = appearance
            .and_then(|appearance| appearance.icon.as_deref())
            .and_then(appearance_glyph)
            .unwrap_or_else(|| Icon::new(IconName::Folder01Icon).into());
        let size = cx.theme().scale.icon.xs;
        Some(
            div()
                .flex()
                .flex_1()
                .min_w(size + px(4.))
                .items_center()
                .when(!is_leading, |folder| folder.justify_end())
                .gap(px(4.))
                .child(div().flex_none().child(icon.size(size)))
                .child(
                    div()
                        .min_w_0()
                        .truncate()
                        .child(basename(folder).to_owned()),
                ),
        )
    }

    fn render_meta(&self, item: &FolioItem, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let text = theme.scale.text;
        let shows_date = self.shows(FolioDetail::Date, cx);
        let shows_tags = self.shows(FolioDetail::Tags, cx) && !item.tags.is_empty();
        let tags = shows_tags.then(|| {
            HairlineTags::first(&item.tags, SHOWN_TAGS)
                .flat()
                .hint(|tag| glyph_core::note_properties::tags::tag_label(tag).into())
        });
        div()
            .flex()
            .flex_none()
            .min_w_0()
            .h(text.base * CHIP_LINE)
            .items_center()
            .gap(px(META_GAP))
            .overflow_hidden()
            .text_size(text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .line_height(px(META_LINE))
            .text_color(theme.colors.text_tertiary)
            .children(shows_date.then(|| self.render_age(item, cx)))
            .children(tags)
            .children(self.render_folder(item, cx))
    }

    pub(super) fn render_details(
        &mut self,
        item: &Arc<FolioItem>,
        shape: RowShape,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let preview = shape.has_preview().then(|| self.preview(item));
        let meta = shape.has_meta().then(|| self.render_meta(item, cx));
        if preview.is_none() && meta.is_none() {
            return None;
        }
        let theme = cx.theme();
        let (colors, text) = (theme.colors, theme.scale.text);
        let details = div()
            .flex()
            .flex_col()
            .flex_none()
            .min_w_0()
            .gap(px(ROW_GAP))
            .children(meta)
            .children(preview.map(|preview| {
                div()
                    .w_full()
                    .line_clamp(PREVIEW_LINES)
                    .text_ellipsis()
                    .text_size(text.sm)
                    .font_weight(FontWeight::NORMAL)
                    .line_height((text.sm * PREVIEW_LINE).floor())
                    .text_color(colors.text_secondary)
                    .child(preview)
            }));
        Some(details.into_any_element())
    }

    pub(super) fn render_cover(
        &self,
        state: &RowState,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let cover = state.extra.cover.as_ref()?;
        let picture = self
            .covers
            .update(cx, |covers, cx| covers.picture(cover, cx));
        let theme = cx.theme();
        let radius = match state.shape {
            RowShape::Line => theme.radius.sm,
            _ => theme.radius.r8,
        };
        Some(
            div()
                .flex_none()
                .self_center()
                .size(rems(state.shape.cover_rems()))
                .overflow_hidden()
                .rounded(radius)
                .border_1()
                .border_color(fade(theme.colors.border_light, 72.))
                .bg(theme.colors.bg_secondary)
                .children(picture.map(|picture| {
                    img(picture)
                        .size_full()
                        .rounded(radius - px(1.))
                        .object_fit(ObjectFit::Cover)
                })),
        )
    }
}

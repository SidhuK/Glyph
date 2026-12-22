use glyph_core::note_properties::tags::split_tag_path;
use gpui::{
    AnyElement, App, Div, Entity, FontWeight, ImageSource, IntoElement, ObjectFit, SharedString,
    StyledText, div, img, prelude::*, px,
};

use super::{
    covers::COVER_HEIGHT,
    face::{CHIP_HEIGHT, CardFace, LINE_GAP, PADDING, TIGHT_PADDING, TITLE_GAP, TITLE_LEADING},
    geometry::LANE_WIDTH,
};
use crate::{
    assets::IconName,
    databases::{
        lane_icon::{LaneKind, status_glyph, status_tone},
        tag_name::tag_name,
    },
    t,
    tags::Tags,
    theme::{ActiveTheme as _, TagTone, ring},
    ui::{
        Hinted as _, Icon, Priority, PriorityGlyph, StatusColors, TaskProgress, appearance_glyph,
    },
};

pub const CARD: &str = "board-card";
const DIMMED: f32 = 0.25;

#[derive(Clone)]
pub struct CardLook {
    pub status_colors: StatusColors,
    pub tags: Option<Entity<Tags>>,
}

fn render_tag(tag: &SharedString, look: &CardLook, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = TagTone::for_name(tag).resolve(theme);
    let (parent, leaf) = split_tag_path(tag);
    let parent_ink = colors.fill.blend(colors.ink_parent);
    let highlights = (!parent.is_empty()).then(|| (0..parent.len(), parent_ink.into()));
    let icon = look.tags.as_ref().and_then(|tags| {
        let icon = IconName::from_name(tags.read(cx).icon(tag, cx))?;
        Some(Icon::new(icon).size(theme.scale.icon.xs).color(colors.ink))
    });
    let hint = t!(
        "collections.boardCard.tagTooltip",
        value = tag_name(tag).to_owned()
    );
    div()
        .id(tag.clone())
        .flex()
        .min_w_0()
        .h_full()
        .items_center()
        .gap(px(4.))
        .px(px(6.))
        .rounded(theme.radius.sm)
        .bg(colors.fill)
        .shadow(vec![ring(1., colors.edge).inset()])
        .text_color(colors.ink)
        .children(icon)
        .child(
            div()
                .min_w_0()
                .truncate()
                .child(StyledText::new(format!("{parent}{leaf}")).with_highlights(highlights)),
        )
        .hinted(hint)
        .into_any_element()
}

fn render_tags(face: &CardFace, look: &CardLook, cx: &App) -> Div {
    let theme = cx.theme();
    let tags = face.tags.iter().map(|tag| render_tag(tag, look, cx));
    let hidden = (face.hidden_tags > 0).then(|| {
        div()
            .flex_none()
            .px(px(2.))
            .text_color(theme.colors.text_tertiary)
            .child(format!("+{}", face.hidden_tags))
    });
    div()
        .flex()
        .min_w_0()
        .h(theme.scale.text.base * CHIP_HEIGHT)
        .items_center()
        .gap(px(4.))
        .text_size(theme.scale.text.xs2)
        .font_weight(FontWeight::MEDIUM)
        .children(tags)
        .children(hidden)
}

fn render_title_row(face: &CardFace, look: &CardLook, cx: &App) -> Div {
    let theme = cx.theme();
    let (text, icon) = (theme.scale.text, theme.scale.icon);
    let line = text.sm * TITLE_LEADING;
    let color = face.color.map(|color| color.resolve(theme));
    let lead = |id: &'static str, glyph: AnyElement, hint: SharedString| {
        div()
            .id(id)
            .flex()
            .flex_none()
            .h(line)
            .items_center()
            .child(glyph)
            .hinted(hint)
    };
    let priority = face.priority.as_ref().map(|value| {
        let glyph = PriorityGlyph::new(Priority::from_value(value)).size(icon.xs);
        let label = LaneKind::Priority.label(value);
        let hint = t!("collections.boardCard.priorityTooltip", value = label);
        lead("card-priority", glyph.into_any_element(), hint)
    });
    let status = face.status.as_ref().map(|value| {
        let tone = status_tone(value, &look.status_colors, theme);
        let label = LaneKind::Status.label(value);
        let hint = t!("collections.boardCard.statusTooltip", value = label);
        let glyph = status_glyph(value, tone, icon.xs);
        lead("card-status", glyph.into_any_element(), hint)
    });
    let appearance = face.icon.as_deref().and_then(appearance_glyph);
    let meta = face.has_meta().then(|| {
        div()
            .flex()
            .flex_none()
            .min_h(line)
            .items_center()
            .gap(px(TITLE_GAP))
            .children(appearance.map(|glyph| {
                div()
                    .flex_none()
                    .text_color(color.unwrap_or(theme.colors.text_tertiary))
                    .child(glyph.size(icon.md))
            }))
            .children(
                face.progress
                    .map(|(completed, total)| TaskProgress::new(completed, total)),
            )
            .children(face.date.clone().map(|(short, full)| {
                div()
                    .id("card-date")
                    .text_size(text.xs)
                    .text_color(theme.colors.text_tertiary)
                    .child(short)
                    .hinted(full)
            }))
    });
    div()
        .flex()
        .min_w_0()
        .items_start()
        .gap(px(TITLE_GAP))
        .children(priority)
        .children(status)
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_size(text.sm)
                .line_height(line)
                .font_weight(FontWeight::MEDIUM)
                .text_color(color.unwrap_or(theme.colors.text_primary))
                .text_ellipsis()
                .line_clamp(2)
                .child(face.title.clone()),
        )
        .children(meta)
}

pub fn render_face(
    face: &CardFace,
    look: &CardLook,
    picture: Option<ImageSource>,
    is_bright: bool,
    cx: &App,
) -> Div {
    let theme = cx.theme();
    let colors = theme.colors;
    let padding = if face.is_tight() {
        TIGHT_PADDING
    } else {
        PADDING
    };
    let cover = face.cover.is_some().then(|| {
        let shade = theme.is_dark() && !is_bright;
        div()
            .relative()
            .flex_none()
            .h(px(COVER_HEIGHT))
            .overflow_hidden()
            .rounded_t(theme.radius.r8)
            .border_b_1()
            .border_color(colors.border_light)
            .bg(colors.bg_secondary)
            .children(picture.map(|picture| {
                img(picture)
                    .size_full()
                    .aspect_ratio(LANE_WIDTH / COVER_HEIGHT)
                    .object_fit(ObjectFit::Cover)
            }))
            .when(shade, |cover| {
                cover.child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(gpui::black().opacity(DIMMED))
                        .group_hover(CARD, |style| style.invisible()),
                )
            })
    });
    let has_tags = !face.tags.is_empty();
    div().flex().flex_col().size_full().children(cover).child(
        div()
            .flex()
            .flex_col()
            .gap(px(LINE_GAP))
            .px(px(PADDING))
            .py(px(padding))
            .child(render_title_row(face, look, cx))
            .when(has_tags, |main| main.child(render_tags(face, look, cx))),
    )
}

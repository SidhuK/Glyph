use std::sync::Arc;

use glyph_core::{folio::FolioItem, home::CardSpot, rel_path::basename};
use gpui::{
    AnyElement, Context, FocusHandle, FontWeight, IntoElement, Role, SharedString, Stateful, div,
    prelude::*, px,
};

use super::{
    colors::{FolderColors, card_fill},
    dates::HomeDates,
    flight::Pose,
    folder::BASELINE_SHIFT,
    lines::home_lines,
    mini_folder::mini_folder,
    page::HomePage,
};
use crate::{
    theme::{ActiveTheme as _, TextColor, ring},
    ui::{Hinted as _, Named as _, Status, StatusGlyph, TaskProgress, appearance_glyph},
};

const RADIUS: f32 = 14.;
const OUTLINE: (f32, f32) = (4., 2.);
const READABLE_SCALE: f32 = 0.7;

pub(super) struct Card<'a> {
    pub note: &'a Arc<FolioItem>,
    pub spot: CardSpot,
    pub width: f32,
    pub pose: Pose,
}

impl HomePage {
    fn render_card_title(
        &self,
        note: &FolioItem,
        dates: HomeDates,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let shows_status = self.layout.look.shows_status;
        let look = self.context.files.read(cx).appearance(&note.note_path);
        let color = look.and_then(|look| look.color.as_deref());
        let color = color.and_then(TextColor::from_id);
        let icon = look.and_then(|look| look.icon.as_deref());
        let status = note.status.as_deref().map(str::trim);
        let status = status
            .filter(|status| shows_status && !status.is_empty())
            .map(|value| {
                let known = Status::from_value(value);
                let label = known.map_or_else(|| value.to_owned().into(), Status::label);
                let items = self.listed_items();
                let color = items.and_then(|items| items.status_colors.of(value));
                div()
                    .id("home-card-status")
                    .flex_none()
                    .hinted(label)
                    .child(StatusGlyph::new(known).color(color).vivid())
            });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .text_size(px(14.))
            .line_height(px(20.))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(match color {
                Some(color) => color.resolve(theme),
                None => theme.colors.text_primary,
            })
            .children(
                icon.and_then(appearance_glyph)
                    .map(|glyph| div().flex_none().child(glyph.size(px(16.)))),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .child(dates.title(&note.note_path)),
            )
            .children(status)
    }

    fn render_card_foot(
        &self,
        note: &FolioItem,
        dates: HomeDates,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let scene = self.scene.as_ref();
        let place = scene.and_then(|scene| scene.view.place.as_deref());
        let look = self.layout.look;
        let folder = look.folder_of(note, place).map(|parent| {
            div()
                .flex()
                .items_center()
                .gap(px(5.))
                .min_w_0()
                .child(mini_folder(FolderColors::mini(
                    self.folder_color(parent),
                    theme,
                )))
                .child(
                    div()
                        .relative()
                        .top(px(BASELINE_SHIFT))
                        .min_w_0()
                        .truncate()
                        .child(SharedString::from(basename(parent).to_owned())),
                )
        });
        let tasks = self.extras.read(cx).shown(&note.note_path, cx).tasks;
        let tasks = tasks.filter(|_| look.shows_tasks);
        let age = look.shows_age.then(|| {
            div()
                .relative()
                .top(px(BASELINE_SHIFT))
                .flex_none()
                .child(dates.age(note.updated.as_deref()))
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(10.))
            .h(px(17.))
            .mt(px(10.))
            .text_size(px(12.))
            .line_height(px(17.))
            .font_weight(FontWeight::NORMAL)
            .text_color(theme.colors.text_secondary)
            .children(age)
            .children(folder)
            .children(tasks.map(|(done, total)| {
                div()
                    .flex_none()
                    .ml_auto()
                    .child(TaskProgress::new(done, total))
            }))
    }

    fn card_frame(&self, card: &Card<'_>, cx: &Context<Self>) -> Stateful<gpui::Div> {
        let (pose, height) = (card.pose, card.spot.height);
        let theme = cx.theme();
        let opacity = pose.opacity.clamp(0., 1.);
        let mut resting = theme.card_shadow();
        for shadow in &mut resting {
            shadow.color.a *= opacity * opacity;
        }
        let raised = theme.raised_card_shadow();
        let (offset, width) = OUTLINE;
        let outline = vec![
            ring(offset + width, theme.colors.interactive_accent),
            ring(offset, theme.colors.bg_primary),
        ];
        div()
            .id(SharedString::from(card.note.note_path.clone()))
            .absolute()
            .left(px(pose.x + card.width * (1. - pose.scale) / 2.))
            .top(px(pose.y + height * (1. - pose.scale) / 2.))
            .w(px(card.width * pose.scale))
            .h(px(height * pose.scale))
            .opacity(opacity)
            .overflow_hidden()
            .rounded(px(RADIUS * pose.scale))
            .bg(card_fill(theme))
            .shadow(resting)
            .hover(move |style| style.shadow(raised))
            .focus_visible(move |style| style.shadow(outline))
    }

    pub(super) fn render_card(
        &self,
        card: &Card<'_>,
        dates: HomeDates,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        let shown = (card.pose.scale - READABLE_SCALE) / (1. - READABLE_SCALE);
        let preview = self.layout.look.shows_preview;
        let lines = preview.then(|| home_lines(&card.note.preview, card.spot.is_cut, cx));
        let has_foot = card.spot.has_foot;
        let foot = has_foot.then(|| self.render_card_foot(card.note, dates, cx));
        let content = div()
            .flex()
            .flex_col()
            .flex_none()
            .w(px(card.width))
            .h(px(card.spot.height))
            .pt(px(14.))
            .px(px(16.))
            .pb(px(12.))
            .opacity(shown.clamp(0., 1.))
            .child(self.render_card_title(card.note, dates, cx))
            .children(lines)
            .children(foot);
        self.card_frame(card, cx).child(content)
    }

    pub(super) fn render_open_card(
        &self,
        card: &Card<'_>,
        focus: &FocusHandle,
        dates: HomeDates,
        cx: &Context<Self>,
    ) -> AnyElement {
        let path = SharedString::from(card.note.note_path.clone());
        let selector = path.clone();
        self.render_card(card, dates, cx)
            .debug_selector(move || format!("home-card:{selector}"))
            .cursor_pointer()
            .named(Role::Button, card.note.title.clone())
            .track_focus(focus)
            .on_click(cx.listener(move |page, _, _, cx| {
                page.context.peek_or_open(path.clone(), cx);
            }))
            .into_any_element()
    }
}

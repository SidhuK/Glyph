use std::collections::HashMap;

use glyph_core::home::{FOLDER_HEIGHT, FOLDER_PEEK, FOLDER_WIDTH, HomeFolder};
use gpui::{
    Context, FontWeight, IndentAdjustment, IntoElement, LineFragment, LineWrapper, SharedString,
    Stateful, Window, div, img, prelude::*, px,
};

use super::{
    colors::FolderColors,
    dates::HomeDates,
    flight::Pose,
    folder_art::{Folder, MARGIN, Sheet, TEXT_LINES, TEXT_SIZE, TEXT_WIDTH},
    page::HomePage,
    scene::SHEETS,
};
use crate::{
    t,
    theme::{ActiveTheme as _, TextColor, ring},
    ui::appearance_glyph,
};

pub(super) const BASELINE_SHIFT: f32 = -1.;
const ICON: (f32, f32, f32) = (10., 9., 24.);
const OUTLINE: (f32, f32) = (4., 2.);
const OUTLINE_RADIUS: f32 = 10.;

fn wrapped(text: &str, wrapper: &mut LineWrapper) -> Vec<String> {
    let mut lines = Vec::with_capacity(TEXT_LINES);
    for line in text.lines() {
        let fragments = [LineFragment::text(line)];
        let breaks = wrapper.wrap_line(&fragments, px(TEXT_WIDTH), IndentAdjustment::NoIndent);
        let mut start = 0;
        for end in breaks.map(|found| found.ix).chain([line.len()]) {
            lines.push(line[start..end].trim().to_owned());
            if lines.len() == TEXT_LINES {
                return lines;
            }
            start = end;
        }
    }
    lines
}

impl HomePage {
    pub(super) fn sheets(
        &self,
        folder: &HomeFolder,
        texts: &HashMap<String, SharedString>,
        dates: HomeDates,
        window: &Window,
        cx: &Context<Self>,
    ) -> Vec<Sheet> {
        let font = gpui::Font {
            family: cx.theme().fonts.ui.clone(),
            weight: FontWeight::NORMAL,
            ..window.text_style().font()
        };
        let mut wrapper = window.text_system().line_wrapper(font, px(TEXT_SIZE));
        folder
            .note_paths
            .iter()
            .take(SHEETS)
            .map(|path| Sheet {
                title: dates.title(path),
                lines: texts
                    .get(path)
                    .map(|text| wrapped(text, &mut wrapper))
                    .unwrap_or_default(),
            })
            .collect()
    }

    pub(super) fn render_art(
        &mut self,
        folder: &HomeFolder,
        sheets: &[Sheet],
        (scale, lift): (f32, f32),
        window: &Window,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let color = folder
            .color
            .and_then(|color| TextColor::from_id(color.as_str()));
        let colors = FolderColors::of(color, theme);
        let icon = folder.icon.as_deref().and_then(appearance_glyph);
        let art = Folder {
            colors,
            sheets,
            lift,
            has_icon: icon.is_some(),
            is_dark: theme.is_dark(),
        };
        let picture = self.art.picture(&art, scale * window.scale_factor());
        let (right, bottom, side) = ICON;
        div()
            .relative()
            .flex_none()
            .w(px(FOLDER_WIDTH * scale))
            .h(px((FOLDER_HEIGHT + FOLDER_PEEK) * scale))
            .children(picture.map(|picture| {
                img(picture)
                    .absolute()
                    .left(px(-MARGIN * scale))
                    .top(px(-MARGIN * scale))
                    .w(px((FOLDER_WIDTH + MARGIN * 2.) * scale))
                    .h(px((FOLDER_HEIGHT + FOLDER_PEEK + MARGIN * 2.) * scale))
            }))
            .children(icon.map(|glyph| {
                div()
                    .absolute()
                    .right(px(right * scale))
                    .bottom(px(bottom * scale))
                    .text_color(colors.mark)
                    .child(glyph.size(px(side * scale)))
            }))
    }

    pub(super) fn render_folder(
        &mut self,
        folder: &HomeFolder,
        sheets: &[Sheet],
        count: usize,
        (scale, lift, pose): (f32, f32, Pose),
        window: &Window,
        cx: &Context<Self>,
    ) -> Stateful<gpui::Div> {
        let art = self.render_art(folder, sheets, (scale * pose.scale, lift), window, cx);
        let theme = cx.theme();
        let width = FOLDER_WIDTH * scale;
        let height = (FOLDER_PEEK + FOLDER_HEIGHT) * scale;
        let shift = (1. - pose.scale) / 2.;
        let (offset, line) = OUTLINE;
        let outline = vec![
            ring(offset + line, theme.colors.interactive_accent),
            ring(offset, theme.colors.bg_primary),
        ];
        let text = |size: f32, leading: f32| {
            div()
                .truncate()
                .text_size(px(size))
                .line_height(px(leading))
        };
        div()
            .id(SharedString::from(folder.path.clone()))
            .absolute()
            .left(px(pose.x))
            .top(px(pose.y))
            .w(px(width))
            .opacity(pose.opacity.clamp(0., 1.))
            .rounded(px(OUTLINE_RADIUS))
            .focus_visible(move |style| style.shadow(outline))
            .child(
                div()
                    .pl(px(width * shift))
                    .pt(px(height * shift))
                    .h(px(height))
                    .child(art),
            )
            .child(
                text(13.5, 19.)
                    .mt(px(10.))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(theme.colors.text_primary)
                    .child(SharedString::from(folder.name.clone())),
            )
            .child(
                text(12., 17.)
                    .relative()
                    .top(px(BASELINE_SHIFT))
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.colors.text_secondary)
                    .child(t!("home.noteCount", count = count)),
            )
    }
}

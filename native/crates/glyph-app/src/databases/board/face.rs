use std::sync::Arc;

use chrono::Datelike as _;
use glyph_core::{
    api::{DatabaseColumn, DatabaseRow},
    databases::board::BoardLane,
    dates::{format_date_time_text, localized::format_month_day, parse_display_date, today},
    rel_path::{basename, split_editable_file_name},
};
use gpui::{App, FontWeight, Pixels, SharedString, Window, px};

use super::{
    Board,
    basis::Basis,
    geometry::{COVER_HEIGHT, LANE_WIDTH},
};
use crate::{
    i18n::app_language,
    notes::Cover,
    theme::{ActiveTheme as _, TextColor, Theme},
    ui::{TAG_HEIGHT, text_width},
};

pub const PADDING: f32 = 12.;
pub const TIGHT_PADDING: f32 = 8.;
pub const LINE_GAP: f32 = 5.;
pub const TITLE_GAP: f32 = 6.;
pub const TITLE_LEADING: f32 = 1.38;
const RETINA: f32 = 2.;
const MOST_LINES: usize = 2;
const SHOWN_TAGS: usize = 3;

#[derive(Clone, Debug, Default)]
pub struct CardFace {
    pub path: SharedString,
    pub title: SharedString,
    pub priority: Option<SharedString>,
    pub status: Option<SharedString>,
    pub icon: Option<SharedString>,
    pub color: Option<TextColor>,
    pub progress: Option<(u32, u32)>,
    pub date: Option<(SharedString, SharedString)>,
    pub tags: Vec<SharedString>,
    pub hidden_tags: usize,
    pub cover: Option<Cover>,
    pub height: Pixels,
}

pub struct FaceMaker<'a> {
    board: &'a Board,
    basis: &'a Basis,
    group: &'a DatabaseColumn,
}

fn card_title(row: &DatabaseRow, lane: &str) -> SharedString {
    let title = row.title.trim();
    let file = split_editable_file_name(basename(&row.note_path)).0.trim();
    let repeats = title.to_lowercase() == lane.to_lowercase() && !file.is_empty();
    match title.is_empty() || repeats {
        true => file.to_owned().into(),
        false => title.to_owned().into(),
    }
}

fn card_date(
    text: &str,
    format: glyph_core::dates::DateDisplayFormat,
) -> Option<(SharedString, SharedString)> {
    let date = parse_display_date(text)?;
    let short = format_month_day(date, app_language(), today().year());
    Some((short.into(), format_date_time_text(text, format).into()))
}

impl CardFace {
    pub fn has_meta(&self) -> bool {
        self.icon.is_some() || self.progress.is_some() || self.date.is_some()
    }

    pub fn is_tight(&self) -> bool {
        self.cover.is_none() && self.tags.is_empty()
    }

    fn title_width(&self, window: &Window, cx: &App) -> Pixels {
        let theme = cx.theme();
        let icon = theme.scale.icon;
        let gap = px(TITLE_GAP);
        let leads = [&self.priority, &self.status].into_iter().flatten().count();
        let date = self
            .date
            .as_ref()
            .map(|(date, _)| text_width(date, theme.scale.text.xs, FontWeight::NORMAL, window, cx));
        let meta = [
            self.icon.as_ref().map(|_| icon.md),
            self.progress.map(|_| icon.md),
            date,
        ];
        let meta = meta.into_iter().flatten();
        let used = meta.fold(px(0.), |total, width| total + width + gap);
        px(LANE_WIDTH - 2. * PADDING) - (icon.xs + gap) * leads as f32 - used
    }

    fn height(&self, lines: usize, theme: &Theme) -> Pixels {
        let text = theme.scale.text;
        let padding = if self.is_tight() {
            TIGHT_PADDING
        } else {
            PADDING
        };
        let cover = self.cover.as_ref().map_or(px(0.), |_| px(COVER_HEIGHT));
        let tags = match self.tags.is_empty() {
            true => px(0.),
            false => px(LINE_GAP) + text.base * TAG_HEIGHT,
        };
        let title = text.sm * TITLE_LEADING * lines as f32;
        ((cover + px(2. * padding) + title + tags) * RETINA).ceil() / RETINA
    }
}

impl<'a> FaceMaker<'a> {
    pub fn new(board: &'a Board, basis: &'a Basis, group: &'a DatabaseColumn) -> Self {
        Self {
            board,
            basis,
            group,
        }
    }

    fn shows(&self, field: &str) -> bool {
        self.basis.fields.contains(&field)
    }

    fn first_value(&self, row: &DatabaseRow, kind: &str, lane: &str) -> Option<SharedString> {
        if !self.shows(kind) {
            return None;
        }
        let is_lane = |value: &str| {
            self.group.has_kind(kind)
                && self.group.lane_id_for_value(value).as_deref() == Some(lane)
        };
        row.properties
            .values()
            .filter(|value| value.kind == kind)
            .filter_map(|value| value.value_text.as_deref())
            .map(str::trim)
            .find(|value| !value.is_empty() && !is_lane(value))
            .map(|value| value.to_owned().into())
    }

    fn icon(&self, path: &str, cx: &App) -> (Option<SharedString>, Option<TextColor>) {
        let context = self.board.collections.read(cx).context();
        let Some(look) = context.files.read(cx).appearance(path) else {
            return (None, None);
        };
        let color = look.color.as_deref().and_then(TextColor::from_id);
        (look.icon.clone().map(Into::into), color)
    }

    pub fn has_icon_of(&self, face: &CardFace, cx: &App) -> bool {
        self.icon(&face.path, cx) == (face.icon.clone(), face.color)
    }

    pub fn face(
        &self,
        row: &Arc<DatabaseRow>,
        lane: &BoardLane,
        window: &mut Window,
        cx: &App,
    ) -> CardFace {
        let (icon, color) = self.icon(&row.note_path, cx);
        let is_lane_tag = |tag: &str| {
            self.group.is_tags() && self.group.lane_id_for_value(tag).as_deref() == Some(&lane.id)
        };
        let tags: Vec<&String> = match self.shows("tags") {
            true => row.tags.iter().filter(|tag| !is_lane_tag(tag)).collect(),
            false => Vec::new(),
        };
        let date = self
            .basis
            .date_column
            .as_ref()
            .filter(|_| self.shows("date"));
        let date = date.and_then(|column| column.cell_value(row).value_text);
        let extra = self.board.extras.read(cx).of(&row.note_path).cloned();
        let extra = extra.unwrap_or_default();
        let shows_tasks = self.basis.shows_progress && self.shows("task_progress");
        let mut face = CardFace {
            path: row.note_path.clone().into(),
            title: card_title(row, &lane.label),
            priority: self.first_value(row, "priority", &lane.id),
            status: self.first_value(row, "status", &lane.id),
            icon,
            color,
            progress: extra.tasks.filter(|_| shows_tasks),
            date: date.and_then(|text| card_date(&text, self.basis.date_format)),
            hidden_tags: tags.len().saturating_sub(SHOWN_TAGS),
            tags: tags
                .into_iter()
                .take(SHOWN_TAGS)
                .map(|tag| tag.clone().into())
                .collect(),
            cover: extra.cover,
            height: px(0.),
        };
        let width = face.title_width(window, cx);
        let lines = self.board.title_lines.count(&face.title, width, window, cx);
        face.height = face.height(lines.min(MOST_LINES), cx.theme());
        face
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::databases::testing::row;

    #[test]
    fn a_card_never_repeats_its_lane_as_a_title() {
        let mut card = row("Work/Kickoff.md", &[]).as_ref().clone();
        card.title = "Doing".to_owned();
        assert_eq!(card_title(&card, "doing"), "Kickoff");
        assert_eq!(card_title(&card, "Done"), "Doing");
        card.title = " ".to_owned();
        assert_eq!(card_title(&card, "Done"), "Kickoff");
    }
}

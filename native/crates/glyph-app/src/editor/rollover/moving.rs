use glyph_core::{
    api::{
        RolloverCandidate, RolloverMoveItem, daily_note_rollover_candidates,
        daily_note_rollover_move,
    },
    dates::{
        iso_date,
        periods::{Period, PeriodKind, next_date},
        today,
    },
    period_notes::is_missing_file_error,
};
use gpui::SharedString;

use super::DailyNote;
use crate::{editor::NoteSpace, t};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Today,
    Tomorrow,
}

impl Target {
    pub fn label(self) -> SharedString {
        match self {
            Self::Today => t!("editor:rollover.moveToday"),
            Self::Tomorrow => t!("editor:rollover.moveTomorrow"),
        }
    }
}

pub fn overdue(space: &NoteSpace, note: &DailyNote) -> Result<Vec<RolloverCandidate>, String> {
    waiting(space, note, None)
}

pub fn waiting(
    space: &NoteSpace,
    note: &DailyNote,
    of: Option<&str>,
) -> Result<Vec<RolloverCandidate>, String> {
    daily_note_rollover_candidates(
        space.core(),
        space.window(),
        note.folder.clone(),
        note.today.clone(),
        of.map(ToOwned::to_owned),
    )
}

pub fn move_to(
    space: &NoteSpace,
    note: &DailyNote,
    target: Target,
    candidates: &[RolloverCandidate],
) -> Result<u32, String> {
    let date = match target {
        Target::Today => Some(today()),
        Target::Tomorrow => next_date(today()),
    };
    let date = date.ok_or_else(|| t!("editor:rollover.invalidDailyNote").to_string())?;
    let period = Period::Day(date);
    let path = period.note_path(&note.folder)?;
    let settings = space.settings();
    let text = match settings.templates.for_period(PeriodKind::Day) {
        None => period.default_content(),
        Some(template) => match space.filled_template_for(template, &path, date) {
            Ok(text) => text,
            Err(error) if is_missing_file_error(&error) => period.default_content(),
            Err(error) => return Err(error),
        },
    };
    let items = candidates.iter().map(|candidate| RolloverMoveItem {
        id: candidate.id.clone(),
        source_path: candidate.source_path.clone(),
        start: candidate.start,
        end: candidate.end,
        source_mtime_ms: candidate.source_mtime_ms,
    });
    let moved = daily_note_rollover_move(
        space.core(),
        space.window(),
        note.folder.clone(),
        path,
        iso_date(date),
        text,
        items.collect(),
    )?;
    Ok(moved.moved_count)
}

pub fn by_day(candidates: Vec<RolloverCandidate>) -> Vec<(String, Vec<RolloverCandidate>)> {
    let mut days: Vec<(String, Vec<RolloverCandidate>)> = Vec::new();
    for candidate in candidates {
        let day = &candidate.original_date;
        match days.iter_mut().find(|(held, _)| held == day) {
            Some((_, group)) => group.push(candidate),
            None => days.push((day.clone(), vec![candidate])),
        }
    }
    days
}

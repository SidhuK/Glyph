use chrono::{Local, NaiveTime, TimeZone};

use crate::dates::periods::{Period, PeriodKind};
use crate::settings::{AppSettings, DailyNotesSettings, TemplateSettings};
use crate::space_fs::read_write::text::{space_open_or_create_text, space_read_text};
use crate::templates::{render_template, TemplateContext};
use crate::Core;

impl DailyNotesSettings {
    pub fn is_enabled(&self, kind: PeriodKind) -> bool {
        match kind {
            PeriodKind::Day => true,
            PeriodKind::Week => self.weekly_notes,
            PeriodKind::Month => self.monthly_notes,
            PeriodKind::Quarter => self.quarterly_notes,
        }
    }
}

impl TemplateSettings {
    pub fn for_period(&self, kind: PeriodKind) -> Option<&str> {
        match kind {
            PeriodKind::Day => &self.daily_note_template,
            PeriodKind::Week => &self.weekly_note_template,
            PeriodKind::Month => &self.monthly_note_template,
            PeriodKind::Quarter => &self.quarterly_note_template,
        }
        .as_deref()
    }
}

pub fn is_missing_file_error(error: &str) -> bool {
    let error = error.to_lowercase();
    [
        "no such file",
        "cannot find the file",
        "path not found",
        "os error 2",
    ]
    .iter()
    .any(|phrase| error.contains(phrase))
}

fn content_for(
    core: &Core,
    window: &str,
    period: Period,
    note_path: &str,
    space_path: &str,
    template_path: Option<&str>,
) -> Result<String, String> {
    let Some(template_path) = template_path else {
        return Ok(period.default_content());
    };
    let template = match space_read_text(core, window, template_path.to_string()) {
        Ok(template) => template,
        Err(error) if is_missing_file_error(&error) => return Ok(period.default_content()),
        Err(error) => return Err(error),
    };
    let date = period
        .anchor_date()
        .and_then(|date| {
            Local
                .from_local_datetime(&date.and_time(NaiveTime::MIN))
                .earliest()
        })
        .ok_or_else(|| "this period has no date".to_string())?;
    Ok(render_template(
        &template.text,
        &TemplateContext {
            destination_path: note_path,
            space_root_path: Some(space_path),
            date,
        },
    ))
}

pub fn period_note_ensure(
    core: &Core,
    window: &str,
    folder: &str,
    period: Period,
    template_path: Option<&str>,
) -> Result<String, String> {
    let note_path = period.note_path(folder)?;
    match space_read_text(core, window, note_path.clone()) {
        Ok(_) => return Ok(note_path),
        Err(error) if is_missing_file_error(&error) => {}
        Err(error) => return Err(error),
    }
    let root = core.space().root_for_window(window)?;
    let space_path = root.to_string_lossy();
    let content = content_for(core, window, period, &note_path, &space_path, template_path)?;
    space_open_or_create_text(
        core,
        window,
        note_path.clone(),
        content,
        Some(space_path.to_string()),
    )?;
    Ok(note_path)
}

pub fn period_note_ensure_with_settings(
    core: &Core,
    window: &str,
    settings: &AppSettings,
    period: Period,
) -> Result<Option<String>, String> {
    let Some(folder) = settings.daily_notes.folder.as_deref() else {
        return Ok(None);
    };
    let template = settings.templates.for_period(period.kind());
    period_note_ensure(core, window, folder, period, template).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dates::parse_iso_date;
    use crate::test_support::TestCore;

    #[test]
    fn creates_a_note_from_its_template_once() {
        let core = TestCore::new();
        let root = core.open_space("main");
        std::fs::create_dir_all(root.join("Templates")).unwrap();
        std::fs::write(
            root.join("Templates/Week.md"),
            "# Week {{iso_week}} from {{date}}\n",
        )
        .unwrap();
        let period = Period::containing(PeriodKind::Week, parse_iso_date("2026-08-23").unwrap());
        let ensure =
            |template| period_note_ensure(&core, "main", "Daily", period, Some(template)).unwrap();

        assert_eq!(ensure("Templates/Week.md"), "Daily/2026-W34.md");
        let note = root.join("Daily/2026-W34.md");
        assert_eq!(
            std::fs::read_to_string(&note).unwrap(),
            "# Week 34 from 2026-08-17\n"
        );
        std::fs::write(&note, "mine").unwrap();
        ensure("Templates/Week.md");
        assert_eq!(std::fs::read_to_string(&note).unwrap(), "mine");
    }

    #[test]
    fn a_missing_template_falls_back_to_a_heading() {
        let core = TestCore::new();
        let root = core.open_space("main");
        let period = Period::Day(parse_iso_date("2026-08-23").unwrap());
        period_note_ensure(&core, "main", "", period, Some("Templates/Gone.md")).unwrap();
        assert_eq!(
            std::fs::read_to_string(root.join("2026-08-23.md")).unwrap(),
            "# 2026-08-23\n"
        );
    }
}

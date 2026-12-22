use chrono::{DateTime, Local, NaiveDate, NaiveTime, TimeZone as _};
use glyph_core::{
    api::{
        TemplateEntry, list_collapse_state_get, list_collapse_state_set, note_create_at,
        templates_list,
    },
    templates::{TemplateContext, render_template},
};

use super::NoteSpace;

impl NoteSpace {
    pub fn folded_branches(&self) -> Result<Vec<String>, String> {
        list_collapse_state_get(&self.core, &self.window, self.path.to_string())
    }

    pub fn keep_folded_branches(&self, keys: Vec<String>) -> Result<(), String> {
        list_collapse_state_set(&self.core, &self.window, self.path.to_string(), keys)
    }

    pub fn create_note(&self, path: &str, text: &str) -> Result<String, String> {
        note_create_at(&self.core, &self.window, path, text)
    }

    pub fn templates(&self, folder: &str) -> Result<Vec<TemplateEntry>, String> {
        templates_list(&self.core, &self.window, folder)
    }

    pub fn filled_template(&self, template: &str) -> Result<String, String> {
        self.fill(template, &self.path, Local::now())
    }

    pub fn filled_template_for(
        &self,
        template: &str,
        path: &str,
        date: NaiveDate,
    ) -> Result<String, String> {
        let midnight = Local.from_local_datetime(&date.and_time(NaiveTime::MIN));
        let date = midnight.earliest().ok_or("this day has no beginning")?;
        self.fill(template, path, date)
    }

    fn fill(&self, template: &str, path: &str, date: DateTime<Local>) -> Result<String, String> {
        let text =
            std::fs::read_to_string(self.root.join(template)).map_err(|error| error.to_string())?;
        let root = self.root.to_string_lossy();
        Ok(render_template(
            &text,
            &TemplateContext {
                destination_path: path,
                space_root_path: Some(&root),
                date,
            },
        ))
    }
}

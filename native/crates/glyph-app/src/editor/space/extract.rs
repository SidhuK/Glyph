use std::path::Path;

use glyph_core::{
    api::{space_list_dir, space_relativize_path},
    note_text::extract::{extracted_note_path, rebase_markdown_links},
    rel_path::{normalize_rel_path, parent_dir},
};

use super::NoteSpace;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Extracted {
    pub title: String,
    pub path: String,
}

fn numbered(title: &str, taken: &[String]) -> String {
    let is_free = |name: &String| {
        let file = format!("{name}.md").to_lowercase();
        !taken.contains(&file)
    };
    let mut names = std::iter::once(title.to_owned())
        .chain((2..).map(|number| format!("{title} {number}")));
    names.find(is_free).unwrap_or_else(|| title.to_owned())
}

impl NoteSpace {
    pub fn folder(&self) -> &str {
        parent_dir(self.path())
    }

    pub fn free_title(&self, title: &str, folder: &str) -> Result<String, String> {
        let dir = (!folder.is_empty()).then(|| folder.to_owned());
        let siblings = space_list_dir(self.core(), self.window(), dir, None, None, None)?;
        let files = siblings.into_iter().filter(|entry| entry.kind == "file");
        let taken: Vec<String> = files.map(|entry| entry.name.to_lowercase()).collect();
        Ok(numbered(title, &taken))
    }

    pub fn folder_inside(&self, chosen: &Path) -> Result<String, String> {
        let chosen = chosen.to_string_lossy().into_owned();
        space_relativize_path(self.core(), self.window(), chosen)
            .map(|folder| normalize_rel_path(&folder))
    }

    pub fn extract(&self, title: &str, folder: &str, markdown: &str) -> Result<Extracted, String> {
        let title = self.free_title(title, folder)?;
        let text = rebase_markdown_links(markdown, self.path(), folder);
        let path = extracted_note_path(&format!("{title}.md"), folder);
        let path = self.create_note(&path, &format!("{}\n", text.trim_end()))?;
        Ok(Extracted { title, path })
    }
}

#[cfg(test)]
mod tests {
    use super::numbered;

    #[test]
    fn a_taken_title_gets_the_next_number() {
        let taken = ["plan.md".to_owned(), "plan 2.md".to_owned()];
        assert_eq!(numbered("Plan", &taken), "Plan 3");
        assert_eq!(numbered("Other", &taken), "Other");
    }
}

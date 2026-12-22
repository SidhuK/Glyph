use std::path::Path;
use std::sync::LazyLock;

use chrono::{DateTime, Datelike, Local, Timelike};
use icu_normalizer::DecomposingNormalizerBorrowed;
use regex::{Captures, Regex};

use crate::dates::{iso_date, periods::quarter_of};
use crate::rel_path::{basename, is_markdown_path, normalize_rel_path, parent_dir};
use crate::space_fs::list::space_list_markdown_files;
use crate::space_fs::read_write::paths::space_relativize_path;
use crate::Core;

static TOKEN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"\{\{\s*([a-zA-Z0-9._-]+)\s*\}\}").expect("template token pattern is valid")
});
static COMBINING_MARKS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{M}+").expect("mark pattern is valid"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TemplateEntry {
    pub rel_path: String,
    pub name: String,
}

#[derive(Clone, Debug)]
pub struct TemplateContext<'a> {
    pub destination_path: &'a str,
    pub space_root_path: Option<&'a str>,
    pub date: DateTime<Local>,
}

fn stem(file_name: &str) -> &str {
    if file_name.to_lowercase().ends_with(".md") {
        return &file_name[..file_name.len() - 3];
    }
    match file_name.rfind('.') {
        Some(index) if index < file_name.len() - 1 => &file_name[..index],
        _ => file_name,
    }
}

fn title_from_stem(stem: &str) -> String {
    let words: Vec<&str> = stem
        .split(|letter: char| letter == '-' || letter == '_' || letter.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect();
    if words.is_empty() {
        "Untitled".to_string()
    } else {
        words.join(" ")
    }
}

fn slugify(title: &str) -> String {
    let decomposed = DecomposingNormalizerBorrowed::new_nfkd().normalize(title);
    let plain = COMBINING_MARKS.replace_all(&decomposed, "").to_lowercase();
    let slug = plain
        .split(|letter: char| !letter.is_ascii_alphanumeric())
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    if slug.is_empty() {
        "untitled".to_string()
    } else {
        slug
    }
}

fn space_name(root: Option<&str>) -> String {
    root.unwrap_or_default()
        .replace('\\', "/")
        .split('/')
        .rfind(|part| !part.is_empty())
        .unwrap_or_default()
        .to_string()
}

pub fn template_variable(token: &str, context: &TemplateContext) -> Option<String> {
    let now = &context.date;
    let file_name = basename(context.destination_path);
    let title = || title_from_stem(stem(file_name));
    Some(match token {
        "title" => title(),
        "title_slug" => slugify(&title()),
        "file_name" => file_name.to_string(),
        "file_stem" => stem(file_name).to_string(),
        "destination_path" => context.destination_path.to_string(),
        "destination_dir" => parent_dir(context.destination_path).to_string(),
        "space_name" => space_name(context.space_root_path),
        "date" | "date_iso" => iso_date(now.date_naive()),
        "time" => now.format("%H:%M").to_string(),
        "datetime" => format!("{} {}", iso_date(now.date_naive()), now.format("%H:%M:%S")),
        "timestamp" => now.timestamp_millis().to_string(),
        "year" => now.year().to_string(),
        "month" => format!("{:02}", now.month()),
        "month_name" => now.format("%B").to_string(),
        "month_short" => now.format("%b").to_string(),
        "day" => format!("{:02}", now.day()),
        "weekday" => now.format("%A").to_string(),
        "weekday_short" => now.format("%a").to_string(),
        "hour" => format!("{:02}", now.hour()),
        "minute" => format!("{:02}", now.minute()),
        "second" => format!("{:02}", now.second()),
        "iso_week" => format!("{:02}", now.iso_week().week()),
        "quarter" => quarter_of(now.date_naive()).to_string(),
        _ => return None,
    })
}

pub fn render_template(markdown: &str, context: &TemplateContext) -> String {
    TOKEN
        .replace_all(markdown, |found: &Captures| {
            template_variable(&found[1].to_lowercase(), context)
                .unwrap_or_else(|| found[0].to_string())
        })
        .into_owned()
}

pub fn is_in_templates_folder(path: &str, templates_folder: Option<&str>) -> bool {
    let folder = normalize_rel_path(templates_folder.unwrap_or_default());
    !folder.is_empty()
        && normalize_rel_path(path)
            .strip_prefix(&folder)
            .is_some_and(|rest| rest.starts_with('/'))
}

pub fn templates_list(
    core: &Core,
    window: &str,
    folder: &str,
) -> Result<Vec<TemplateEntry>, String> {
    let entries =
        space_list_markdown_files(core, window, Some(folder.to_string()), Some(true), None)?;
    Ok(entries
        .into_iter()
        .map(|entry| TemplateEntry {
            rel_path: entry.rel_path,
            name: entry.name,
        })
        .collect())
}

pub fn template_from_picked_file(
    core: &Core,
    window: &str,
    templates_folder: &str,
    picked: &Path,
) -> Result<Option<TemplateEntry>, String> {
    let root = core.space().root_for_window(window)?;
    let relative = |path: &Path| {
        space_relativize_path(core, window, path.to_string_lossy().into_owned())
            .map(|path| normalize_rel_path(&path))
    };
    let folder = relative(&root.join(templates_folder))?;
    let Ok(rel_path) = relative(picked) else {
        return Ok(None);
    };
    let is_template = is_markdown_path(&rel_path)
        && (folder.is_empty() || is_in_templates_folder(&rel_path, Some(&folder)));
    Ok(is_template.then(|| TemplateEntry {
        name: basename(&rel_path).to_string(),
        rel_path,
    }))
}

#[cfg(test)]
mod tests {
    use chrono::TimeZone;

    use super::*;

    fn context<'a>(destination_path: &'a str, space_root_path: &'a str) -> TemplateContext<'a> {
        TemplateContext {
            destination_path,
            space_root_path: Some(space_root_path),
            date: Local.with_ymd_and_hms(2026, 3, 18, 9, 5, 7).unwrap(),
        }
    }

    fn check(context: &TemplateContext, expected: &[(&str, &str)]) {
        for (token, value) in expected {
            assert_eq!(
                template_variable(token, context).as_deref(),
                Some(*value),
                "{token}"
            );
        }
    }

    #[test]
    fn derives_title_and_destination_from_the_path() {
        check(
            &context("projects/my-new-note.md", "/Users/tester/Notes"),
            &[
                ("title", "my new note"),
                ("title_slug", "my-new-note"),
                ("file_name", "my-new-note.md"),
                ("file_stem", "my-new-note"),
                ("destination_dir", "projects"),
                ("space_name", "Notes"),
            ],
        );
    }

    #[test]
    fn renders_date_and_time_variables() {
        check(
            &context("daily/2026-03-18.md", ""),
            &[
                ("date", "2026-03-18"),
                ("time", "09:05"),
                ("datetime", "2026-03-18 09:05:07"),
                ("year", "2026"),
                ("month", "03"),
                ("month_name", "March"),
                ("month_short", "Mar"),
                ("day", "18"),
                ("weekday", "Wednesday"),
                ("weekday_short", "Wed"),
                ("hour", "09"),
                ("minute", "05"),
                ("second", "07"),
                ("iso_week", "12"),
                ("quarter", "1"),
            ],
        );
    }

    #[test]
    fn replaces_known_tokens_and_keeps_unknown_ones() {
        let rendered = render_template(
            "# {{title}}\n- Slug: {{ Title_Slug }}\n- Space: {{space_name}}\n- Unknown: {{custom_field}}",
            &context("projects/my-note.md", "/Users/tester/Glyph Space"),
        );
        assert_eq!(
            rendered,
            "# my note\n- Slug: my-note\n- Space: Glyph Space\n- Unknown: {{custom_field}}"
        );
    }

    #[test]
    fn slugs_drop_accents() {
        assert_eq!(slugify("Crème Brûlée!"), "creme-brulee");
        assert_eq!(slugify("日本"), "untitled");
    }

    #[test]
    fn a_root_templates_folder_marks_nothing() {
        assert!(is_in_templates_folder(
            "Templates/Daily.md",
            Some("Templates/")
        ));
        assert!(!is_in_templates_folder("Templates.md", Some("Templates")));
        assert!(!is_in_templates_folder("Daily.md", Some("")));
        assert!(!is_in_templates_folder("Daily.md", None));
    }
}

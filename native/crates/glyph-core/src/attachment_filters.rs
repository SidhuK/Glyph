use std::collections::HashSet;

use crate::dates::localized::format_decimal;
use crate::language::AppLanguage;
use crate::space_fs::read_write::attachments::scan::{AttachmentEntry, AttachmentKind};
use crate::text_order::compare_alphabetic;

const THUMBNAIL_EXTENSIONS: [&str; 8] = ["png", "jpg", "jpeg", "webp", "gif", "svg", "bmp", "avif"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttachmentUsage {
    #[default]
    Unused,
    All,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum AttachmentSort {
    #[default]
    Size,
    Name,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AttachmentTotals {
    pub count: usize,
    pub bytes: u64,
}

#[derive(Clone, Debug, Default)]
pub struct AttachmentFilters {
    pub usage: AttachmentUsage,
    pub sort: AttachmentSort,
    pub query: String,
    selection: HashSet<String>,
}

impl AttachmentEntry {
    pub fn is_unused(&self) -> bool {
        self.referenced_by.is_empty()
    }

    pub fn has_thumbnail(&self) -> bool {
        self.kind == AttachmentKind::Image
            && THUMBNAIL_EXTENSIONS
                .contains(&crate::rel_path::file_extension(&self.rel_path).as_str())
    }
}

impl AttachmentTotals {
    pub fn of<'a>(entries: impl IntoIterator<Item = &'a AttachmentEntry>) -> Self {
        entries
            .into_iter()
            .fold(Self::default(), |totals, entry| Self {
                count: totals.count + 1,
                bytes: totals.bytes + entry.size,
            })
    }
}

impl AttachmentFilters {
    pub fn visible<'a>(&self, attachments: &'a [AttachmentEntry]) -> Vec<&'a AttachmentEntry> {
        let query = self.query.trim().to_lowercase();
        let mut visible: Vec<_> = attachments
            .iter()
            .filter(|entry| self.usage == AttachmentUsage::All || entry.is_unused())
            .filter(|entry| entry.rel_path.to_lowercase().contains(&query))
            .collect();
        match self.sort {
            AttachmentSort::Size => visible.sort_by_key(|entry| std::cmp::Reverse(entry.size)),
            AttachmentSort::Name => visible.sort_by(|left, right| {
                compare_alphabetic(&left.name, &right.name)
                    .then_with(|| compare_alphabetic(&left.rel_path, &right.rel_path))
            }),
        }
        visible
    }

    pub fn selected<'a>(&self, attachments: &'a [AttachmentEntry]) -> Vec<&'a AttachmentEntry> {
        let mut visible = self.visible(attachments);
        visible.retain(|entry| self.is_selected(entry));
        visible
    }

    pub fn is_selected(&self, entry: &AttachmentEntry) -> bool {
        entry.is_unused() && self.selection.contains(&entry.rel_path)
    }

    pub fn toggle(&mut self, rel_path: &str) {
        if !self.selection.remove(rel_path) {
            self.selection.insert(rel_path.to_string());
        }
    }

    pub fn select_all(&mut self, attachments: &[AttachmentEntry]) {
        self.selection = self
            .visible(attachments)
            .into_iter()
            .filter(|entry| entry.is_unused())
            .map(|entry| entry.rel_path.clone())
            .collect();
    }

    pub fn clear_selection(&mut self) {
        self.selection.clear();
    }

    pub fn is_all_selected(&self, attachments: &[AttachmentEntry]) -> bool {
        let mut selectable = self
            .visible(attachments)
            .into_iter()
            .filter(|entry| entry.is_unused())
            .peekable();
        selectable.peek().is_some()
            && selectable.all(|entry| self.selection.contains(&entry.rel_path))
    }
}

fn byte_units(language: AppLanguage) -> [&'static str; 4] {
    match language {
        AppLanguage::En => [" byte", " kB", " MB", " GB"],
        AppLanguage::Es | AppLanguage::Pl => [" B", " kB", " MB", " GB"],
        AppLanguage::Ja => [" byte", " KB", " MB", " GB"],
        AppLanguage::De => [" Byte", " kB", " MB", " GB"],
        AppLanguage::Fr => ["\u{a0}o", "\u{a0}ko", "\u{a0}Mo", "\u{a0}Go"],
        AppLanguage::Ko => ["byte", "kB", "MB", "GB"],
        AppLanguage::PtBr => [" bytes", " kB", " MB", " GB"],
    }
}

pub fn format_bytes(bytes: u64, language: AppLanguage) -> String {
    let units = byte_units(language);
    let mut unit = 0;
    let mut size = 1u64;
    while bytes / size >= 1024 && unit < units.len() - 1 {
        size *= 1024;
        unit += 1;
    }
    let tenths = (u128::from(bytes) * 10 + u128::from(size / 2)) / u128::from(size);
    let number = format_decimal(tenths as i64, 1, language);
    format!("{number}{}", units[unit])
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(rel_path: &str, size: u64, referenced_by: &[&str]) -> AttachmentEntry {
        AttachmentEntry {
            rel_path: rel_path.to_string(),
            name: crate::rel_path::basename(rel_path).to_string(),
            kind: AttachmentKind::Image,
            size,
            referenced_by: referenced_by.iter().map(|path| path.to_string()).collect(),
        }
    }

    #[test]
    fn only_visible_unused_files_can_be_selected() {
        let mut files = vec![
            entry("a/b.png", 10, &[]),
            entry("a/A.HEIC", 30, &[]),
            entry("c.png", 20, &["n.md"]),
        ];
        let mut filters = AttachmentFilters::default();
        let paths = |entries: Vec<&AttachmentEntry>| -> Vec<String> {
            entries.iter().map(|entry| entry.rel_path.clone()).collect()
        };
        assert_eq!(paths(filters.visible(&files)), ["a/A.HEIC", "a/b.png"]);
        filters.usage = AttachmentUsage::All;
        filters.sort = AttachmentSort::Name;
        assert_eq!(
            paths(filters.visible(&files)),
            ["a/A.HEIC", "a/b.png", "c.png"]
        );
        assert!(!filters.is_all_selected(&files));
        filters.select_all(&files);
        assert!(filters.is_all_selected(&files));
        let totals = AttachmentTotals::of(filters.selected(&files));
        assert_eq!(
            totals,
            AttachmentTotals {
                count: 2,
                bytes: 40
            }
        );
        files[0].referenced_by.push("n.md".to_string());
        assert_eq!(paths(filters.selected(&files)), ["a/A.HEIC"]);
        filters.query = " C.P".to_string();
        assert!(filters.selected(&files).is_empty());
        assert!(files[0].has_thumbnail());
        assert!(!files[1].has_thumbnail());
    }

    #[test]
    fn sizes_follow_the_app_language() {
        assert_eq!(format_bytes(1023, AppLanguage::En), "1,023 byte");
        assert_eq!(format_bytes(1536, AppLanguage::En), "1.5 kB");
        assert_eq!(format_bytes(1536, AppLanguage::De), "1,5 kB");
        assert_eq!(format_bytes(2 * 1024 * 1024, AppLanguage::Ko), "2MB");
        assert_eq!(format_bytes(5 << 40, AppLanguage::En), "5,120 GB");
    }
}

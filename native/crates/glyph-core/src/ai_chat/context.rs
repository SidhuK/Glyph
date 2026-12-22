use std::sync::LazyLock;

use regex::{Captures, Regex};

use crate::ai_rig::context::{
    AiContextAttachment, AiContextBuildRequest, AiContextBuildResponse, AiContextIndexItem,
    AiContextIndexResponse, AiContextManifestItem,
};
use crate::rel_path::normalize_rel_path;
use crate::string_enum::string_enum;

const CHAR_BUDGET: usize = 12_000;
const SUGGESTION_LIMIT: usize = 120;
const CHARS_PER_TOKEN: usize = 4;

static MENTION: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(^|\s)@([^\s@]+)").expect("mention pattern compiles"));
static WIDE_SPACE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\s{2,}").expect("space pattern compiles"));

string_enum! {
    pub enum ContextKind {
        Folder => "folder",
        File => "file",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContextEntry {
    pub kind: ContextKind,
    pub path: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct AttachedContext {
    entries: Vec<ContextEntry>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelectedPassage {
    pub label: String,
    pub text: String,
}

fn has_path(items: &[AiContextIndexItem], path: &str) -> bool {
    items.iter().any(|item| item.path == path)
}

impl AttachedContext {
    pub fn entries(&self) -> &[ContextEntry] {
        &self.entries
    }

    pub fn contains(&self, kind: ContextKind, path: &str) -> bool {
        let path = normalize_rel_path(path);
        self.entries
            .iter()
            .any(|entry| entry.kind == kind && entry.path == path)
    }

    pub fn attach(&mut self, kind: ContextKind, path: &str) {
        let path = normalize_rel_path(path);
        let is_missing_file = kind == ContextKind::File && path.is_empty();
        if !is_missing_file && !self.contains(kind, &path) {
            self.entries.push(ContextEntry { kind, path });
        }
    }

    pub fn detach(&mut self, kind: ContextKind, path: &str) {
        let path = normalize_rel_path(path);
        self.entries
            .retain(|entry| entry.kind != kind || entry.path != path);
    }

    pub fn attach_mentions(&mut self, input: &str, index: &AiContextIndexResponse) -> String {
        let mut has_mentions = false;
        let text = MENTION.replace_all(input, |found: &Captures| {
            let path = normalize_rel_path(&found[2]);
            let kind = if has_path(&index.files, &path) {
                ContextKind::File
            } else if has_path(&index.folders, &path) {
                ContextKind::Folder
            } else {
                return found[0].to_string();
            };
            self.attach(kind, &path);
            has_mentions = true;
            found[1].to_string()
        });
        if has_mentions {
            WIDE_SPACE.replace_all(&text, " ").trim().to_string()
        } else {
            input.trim().to_string()
        }
    }

    pub fn build_request(&self) -> AiContextBuildRequest {
        AiContextBuildRequest {
            attachments: self
                .entries
                .iter()
                .map(|entry| AiContextAttachment {
                    kind: entry.kind.to_string(),
                    path: entry.path.clone(),
                    label: Some(if entry.path.is_empty() {
                        "Space".to_string()
                    } else {
                        entry.path.clone()
                    }),
                })
                .collect(),
            char_budget: Some(CHAR_BUDGET as u32),
        }
    }
}

pub fn context_suggestions(index: &AiContextIndexResponse, query: &str) -> Vec<ContextEntry> {
    let query = query.trim().to_lowercase();
    if query.is_empty() {
        return Vec::new();
    }
    let folders = index.folders.iter().map(|item| (ContextKind::Folder, item));
    let files = index.files.iter().map(|item| (ContextKind::File, item));
    folders
        .chain(files)
        .filter(|(_, item)| item.label.to_lowercase().contains(&query))
        .take(SUGGESTION_LIMIT)
        .map(|(kind, item)| ContextEntry {
            kind,
            path: item.path.clone(),
        })
        .collect()
}

pub fn with_selected_passage(
    mut built: AiContextBuildResponse,
    selection: &SelectedPassage,
) -> AiContextBuildResponse {
    let header = format!("# Selected passage\nSource: {}\n", selection.label);
    let suffix = if built.payload.is_empty() {
        String::new()
    } else {
        format!("\n\n---\n\n{}", built.payload)
    };
    let used = header.chars().count() + suffix.chars().count();
    let text: String = selection
        .text
        .chars()
        .take(CHAR_BUDGET.saturating_sub(used))
        .collect();
    let chars = text.chars().count();
    built.payload = format!("{header}{text}{suffix}")
        .chars()
        .take(CHAR_BUDGET)
        .collect();
    built.manifest.items.insert(
        0,
        AiContextManifestItem {
            kind: "selection".to_string(),
            label: selection.label.clone(),
            chars,
            est_tokens: chars.div_ceil(CHARS_PER_TOKEN),
            truncated: text.len() < selection.text.len(),
        },
    );
    built.manifest.total_chars = built.payload.chars().count();
    built.manifest.est_tokens = built.manifest.total_chars.div_ceil(CHARS_PER_TOKEN);
    built
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_rig::context::AiContextManifest;

    fn index() -> AiContextIndexResponse {
        let item = |path: &str| AiContextIndexItem {
            path: path.to_string(),
            label: path.to_string(),
        };
        AiContextIndexResponse {
            folders: vec![item("Work")],
            files: vec![item("Work/plan.md")],
        }
    }

    #[test]
    fn mentions_become_attachments() {
        let mut context = AttachedContext::default();
        let text =
            context.attach_mentions("compare @Work/plan.md with @Work and @nobody", &index());
        assert_eq!(text, "compare with and @nobody");
        assert!(context.contains(ContextKind::File, "/Work/plan.md"));
        assert_eq!(context.build_request().attachments.len(), 2);
        context.detach(ContextKind::Folder, "Work");
        assert_eq!(context.entries().len(), 1);
        assert_eq!(context_suggestions(&index(), "WORK").len(), 2);
    }

    #[test]
    fn a_selected_passage_leads_within_the_budget() {
        let built = AiContextBuildResponse {
            payload: "notes".to_string(),
            manifest: AiContextManifest {
                items: Vec::new(),
                total_chars: 5,
                est_tokens: 2,
            },
        };
        let selection = SelectedPassage {
            label: "a.md".to_string(),
            text: "é".repeat(20_000),
        };
        let built = with_selected_passage(built, &selection);
        assert_eq!(built.manifest.total_chars, CHAR_BUDGET);
        assert!(built.manifest.items[0].truncated);
        assert!(built
            .payload
            .starts_with("# Selected passage\nSource: a.md\n"));
        assert!(built.payload.ends_with("---\n\nnotes"));
    }
}

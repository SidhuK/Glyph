use super::commands::{TagRefactorFailure, TagRefactorPlan};
use crate::index::tags::PEOPLE_TAG_NAMESPACE;
use crate::note_properties::tags::normalize_tag_token;
use crate::rel_path::is_same_or_inside;
use crate::string_enum::string_enum;
use crate::ui_text::UiText;

const LISTED_ITEMS: usize = 5;

string_enum! {
    pub enum TagRefactorAction {
        Rename => "rename",
        Merge => "merge",
        Delete => "delete",
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TagTargetError {
    Invalid { written: String },
    Same,
    InsideItself,
    MergeTargetMissing { tag: String },
}

impl TagTargetError {
    pub fn message(&self, text: &dyn UiText) -> String {
        let (key, values) = match self {
            Self::Invalid { written } => ("invalid", vec![("name", written.clone())]),
            Self::Same => ("same", Vec::new()),
            Self::InsideItself => ("inside", Vec::new()),
            Self::MergeTargetMissing { tag } => ("mergeMissing", vec![("tag", tag.clone())]),
        };
        text.text(&format!("shell:tags.refactor.{key}"), &values)
    }
}

pub fn tag_refactor_target(
    action: TagRefactorAction,
    from: &str,
    input: &str,
    known_tags: &[String],
) -> Result<String, TagTargetError> {
    let written = input.trim().trim_start_matches('#').trim();
    let target = normalize_tag_token(written)
        .filter(|tag| *tag == written.to_lowercase())
        .filter(|tag| !is_same_or_inside(tag, PEOPLE_TAG_NAMESPACE.trim_end_matches('/')))
        .ok_or_else(|| TagTargetError::Invalid {
            written: written.to_string(),
        })?;
    if target == from {
        return Err(TagTargetError::Same);
    }
    if is_same_or_inside(&target, from) {
        return Err(TagTargetError::InsideItself);
    }
    if action == TagRefactorAction::Merge && !known_tags.contains(&target) {
        return Err(TagTargetError::MergeTargetMissing { tag: target });
    }
    Ok(written.to_string())
}

fn listed(items: impl ExactSizeIterator<Item = String>) -> String {
    let is_cut = items.len() > LISTED_ITEMS;
    let mut lines: Vec<String> = items.take(LISTED_ITEMS).collect();
    if is_cut {
        lines.push("…".to_string());
    }
    lines.join("\n")
}

pub fn tag_refactor_failures(failures: &[TagRefactorFailure], text: &dyn UiText) -> String {
    listed(failures.iter().map(|failure| {
        let reason = text.text(
            &format!("shell:tags.refactor.reasons.{}", failure.reason),
            &[],
        );
        match failure
            .detail
            .as_deref()
            .filter(|detail| !detail.is_empty())
        {
            Some(detail) => format!("{}: {reason} ({detail})", failure.path),
            None => format!("{}: {reason}", failure.path),
        }
    }))
}

pub fn tag_refactor_summary(
    action: TagRefactorAction,
    plan: &TagRefactorPlan,
    text: &dyn UiText,
) -> String {
    let message = |key: &str, count: usize| {
        text.text(
            &format!("shell:tags.refactor.{key}"),
            &[("count", count.to_string())],
        )
    };
    let with_tags = |key: &str, tags: &[String]| {
        let tag_list = listed(tags.iter().map(|tag| format!("#{tag}")));
        format!("{}\n{tag_list}", message(key, tags.len()))
    };
    let inline: usize = plan.notes.iter().map(|note| note.inline_count).sum();
    let frontmatter: usize = plan.notes.iter().map(|note| note.frontmatter_count).sum();
    let mut paragraphs = vec![text.text(
        "shell:tags.refactor.scope",
        &[
            ("count", plan.notes.len().to_string()),
            ("inline", inline.to_string()),
            ("frontmatter", frontmatter.to_string()),
        ],
    )];
    if !plan.descendant_tags.is_empty() {
        paragraphs.push(with_tags("descendants", &plan.descendant_tags));
    }
    if action == TagRefactorAction::Rename && !plan.conflicts.is_empty() {
        paragraphs.push(with_tags("mergeNotice", &plan.conflicts));
    }
    if action == TagRefactorAction::Delete {
        paragraphs.push(message("deleteNotice", plan.notes.len()));
    }
    if !plan.failures.is_empty() {
        paragraphs.push(format!(
            "{}\n{}",
            message("skippedNotice", plan.failures.len()),
            tag_refactor_failures(&plan.failures, text)
        ));
    }
    paragraphs.join("\n\n")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::tag_refactor::commands::TagRefactorNote;
    use crate::ui_text::EnglishText;

    #[test]
    fn checks_the_target_before_planning() {
        let known = ["work".to_string(), "home".to_string()];
        let check = |action, input| tag_refactor_target(action, "work", input, &known);
        let rename = |input| check(TagRefactorAction::Rename, input);
        assert_eq!(rename(" #Office "), Ok("Office".to_string()));
        assert_eq!(rename("Work"), Err(TagTargetError::Same));
        assert_eq!(rename("work/now"), Err(TagTargetError::InsideItself));
        for invalid in ["", "people/ada", "two words"] {
            assert!(matches!(
                rename(invalid),
                Err(TagTargetError::Invalid { .. })
            ));
        }
        let merge = |input| check(TagRefactorAction::Merge, input);
        assert_eq!(merge("home"), Ok("home".to_string()));
        let missing = merge("office").unwrap_err();
        assert_eq!(
            missing.message(&EnglishText),
            "#office does not exist yet. Use Rename to create it."
        );
    }

    #[test]
    fn summarises_what_will_change() {
        let note = TagRefactorNote {
            path: "a.md".to_string(),
            mtime_ms: 1,
            inline_count: 2,
            frontmatter_count: 1,
        };
        let plan = TagRefactorPlan {
            notes: vec![note.clone(), note],
            descendant_tags: (0..7).map(|index| format!("work/{index}")).collect(),
            conflicts: vec!["home".to_string()],
            failures: Vec::new(),
        };
        let summary = tag_refactor_summary(TagRefactorAction::Merge, &plan, &EnglishText);
        assert_eq!(
            summary,
            "Updates 2 notes (4 inline, 2 in properties).\n\nIncludes 7 nested tags.\n#work/0\n#work/1\n#work/2\n#work/3\n#work/4\n…"
        );
    }
}

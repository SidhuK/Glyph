use std::collections::HashSet;
use std::sync::LazyLock;

use regex::Regex;

use crate::index::tags::tag_segment_pattern;
use crate::index::types::TagCount;
use crate::text_order::compare_alphabetic;

pub use crate::index::tags::inline_tag_pattern;

static UNSUPPORTED: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"[^\p{L}\p{M}\p{N}_/-]").expect("unsupported tag character pattern is valid")
});

const TAG_COLOR_SLOTS: [&str; 7] = ["red", "orange", "yellow", "green", "cyan", "blue", "purple"];
const MIN_SUGGESTION_LENGTH: usize = 2;

pub fn is_hex_color_code(name: &str) -> bool {
    matches!(name.len(), 3 | 4 | 6 | 8)
        && name.chars().all(|digit| digit.is_ascii_hexdigit())
        && name.contains(|digit: char| digit.is_ascii_digit())
        && name.contains(|digit: char| digit.is_ascii_alphabetic())
}

pub fn tag_color_slot(name: &str) -> &'static str {
    let key = name.trim().trim_start_matches('#').to_lowercase();
    let hash = key.encode_utf16().fold(0f64, |hash, unit| {
        let shifted = (hash as i64 as i32) << 5;
        f64::from(unit) + (f64::from(shifted) - hash)
    });
    TAG_COLOR_SLOTS[(hash.abs() % TAG_COLOR_SLOTS.len() as f64) as usize]
}

fn sanitized(value: &str) -> String {
    let lowered = value.trim().trim_start_matches('#').to_lowercase();
    let dashed = lowered
        .split(char::is_whitespace)
        .filter(|part| !part.is_empty())
        .collect::<Vec<_>>()
        .join("-");
    UNSUPPORTED.replace_all(&dashed, "").into_owned()
}

pub fn normalize_tag_token(value: &str) -> Option<String> {
    let normalized = sanitized(value);
    normalized
        .split('/')
        .all(|segment| tag_segment_pattern().is_match(segment))
        .then_some(normalized)
}

pub fn normalize_tag_draft(value: &str) -> String {
    let normalized = sanitized(value);
    if normalized.starts_with('/') {
        String::new()
    } else {
        normalized
    }
}

pub fn tag_label(tag: &str) -> String {
    if tag.starts_with('#') {
        tag.to_string()
    } else {
        format!("#{tag}")
    }
}

pub fn split_tag_path(tag: &str) -> (&str, &str) {
    let name = tag.trim_start_matches('#');
    name.split_at(name.rfind('/').map_or(0, |slash| slash + 1))
}

fn suggestion_rank(tag: &str, draft: &str) -> u8 {
    match tag.strip_prefix(draft) {
        Some("") => 0,
        Some(rest) if draft.ends_with('/') || rest.starts_with('/') => 1,
        Some(_) => 2,
        None => 3,
    }
}

pub fn tag_suggestions(
    available: &[TagCount],
    selected: &[String],
    draft: &str,
    limit: usize,
) -> Vec<TagCount> {
    let draft = normalize_tag_draft(draft);
    if draft.encode_utf16().count() < MIN_SUGGESTION_LENGTH {
        return Vec::new();
    }
    let selected: HashSet<String> = selected
        .iter()
        .filter_map(|tag| normalize_tag_token(tag))
        .collect();
    let mut matches: Vec<&TagCount> = available
        .iter()
        .filter(|tag| tag.is_explicit && !selected.contains(&tag.tag) && tag.tag.contains(&draft))
        .collect();
    matches.sort_by(|left, right| {
        suggestion_rank(&left.tag, &draft)
            .cmp(&suggestion_rank(&right.tag, &draft))
            .then_with(|| compare_alphabetic(&left.tag, &right.tag))
    });
    matches.into_iter().take(limit).cloned().collect()
}

pub fn tag_picker_options(available: &[TagCount], query: &str, limit: usize) -> Vec<TagCount> {
    let suggestions = tag_suggestions(available, &[], query, limit);
    if !suggestions.is_empty() {
        return suggestions;
    }
    let draft = normalize_tag_draft(query);
    available
        .iter()
        .filter(|tag| tag.is_explicit && tag.tag.to_lowercase().contains(&draft))
        .take(limit)
        .cloned()
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tag(tag: &str, direct_count: u32, is_explicit: bool) -> TagCount {
        TagCount {
            tag: tag.to_string(),
            direct_count,
            total_count: direct_count,
            depth: tag.matches('/').count() as u32,
            is_explicit,
        }
    }

    #[test]
    fn splits_a_tag_into_its_parent_folders_and_leaf() {
        assert_eq!(split_tag_path("#project/glyph"), ("project/", "glyph"));
        assert_eq!(split_tag_path("a/b/c"), ("a/b/", "c"));
        assert_eq!(split_tag_path("#design"), ("", "design"));
    }

    #[test]
    fn normalizes_nested_tokens_and_rejects_empty_segments() {
        assert_eq!(
            normalize_tag_token("#Work/Today/Further").as_deref(),
            Some("work/today/further")
        );
        assert_eq!(normalize_tag_token("#work//today"), None);
        assert_eq!(normalize_tag_token("#work/"), None);
        assert_eq!(
            normalize_tag_token(" two  words! ").as_deref(),
            Some("two-words")
        );
    }

    #[test]
    fn preserves_unicode_letters() {
        assert_eq!(
            normalize_tag_token("#Næring/ØL/År").as_deref(),
            Some("næring/øl/år")
        );
        assert_eq!(normalize_tag_token("#İ").as_deref(), Some("i̇"));
        assert_eq!(normalize_tag_token("#\u{301}accent"), None);
    }

    #[test]
    fn keeps_partial_path_prefixes_for_autocomplete() {
        assert_eq!(normalize_tag_draft("#Work/Today/"), "work/today/");
    }

    #[test]
    fn prioritizes_explicit_descendants_for_suggestions() {
        let available = [
            tag("work", 3, true),
            tag("work/today", 2, true),
            tag("work/today/further", 1, true),
            tag("work/virtual", 0, false),
            tag("homework", 1, true),
        ];
        let names = |draft| {
            tag_suggestions(&available, &[], draft, 8)
                .into_iter()
                .map(|tag| tag.tag)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("work/"), ["work/today", "work/today/further"]);
        assert_eq!(
            names("work"),
            ["work", "work/today", "work/today/further", "homework"]
        );
        assert!(names("w").is_empty());
    }

    fn picker(available: &[TagCount], query: &str, limit: usize) -> Vec<String> {
        tag_picker_options(available, query, limit)
            .into_iter()
            .map(|tag| tag.tag)
            .collect()
    }

    #[test]
    fn the_picker_leaves_virtual_tags_out() {
        let available = [
            tag("work", 3, true),
            tag("work/virtual", 0, false),
            tag("personal", 1, true),
        ];
        assert_eq!(picker(&available, "", usize::MAX), ["work", "personal"]);
        assert!(picker(&available, "virtual", usize::MAX).is_empty());
        assert_eq!(
            picker(&available, "/work", usize::MAX),
            ["work", "personal"]
        );
    }

    #[test]
    fn the_picker_keeps_every_explicit_tag_up_to_the_limit() {
        let many: Vec<TagCount> = (0..45)
            .map(|index| tag(&format!("tag-{index}"), 1, true))
            .collect();
        let names: Vec<String> = many.iter().map(|tag| tag.tag.clone()).collect();
        assert_eq!(picker(&many, "", usize::MAX), names);
        assert_eq!(picker(&many, "", 8).len(), 8);
    }

    #[test]
    fn color_slots_match_the_previous_app() {
        for (name, slot) in SLOTS {
            assert_eq!(tag_color_slot(name), *slot, "{name}");
        }
        assert_eq!(tag_color_slot("#Work"), tag_color_slot("work"));
    }

    const SLOTS: &[(&str, &str)] = &[
        ("work", "purple"),
        ("design", "red"),
        ("project/glyph", "green"),
        ("a-rather-long-tag-name-that-overflows", "orange"),
        ("næring", "red"),
        ("日本語", "blue"),
        ("todo", "purple"),
    ];
}

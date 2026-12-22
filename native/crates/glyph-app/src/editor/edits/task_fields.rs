use std::{ops::Range, sync::LazyLock};

use regex::Regex;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FieldKey {
    Priority,
    Due,
}

impl FieldKey {
    const fn name(self) -> &'static str {
        match self {
            Self::Priority => "priority",
            Self::Due => "due",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TaskFieldSpan {
    pub key: String,
    pub value: String,
    pub range: Range<usize>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineEdit {
    pub range: Range<usize>,
    pub text: String,
}

const ORDER: [&str; 4] = ["priority", "due", "completion", "cancelled"];
const SEPARATOR: &str = "  ";

fn pattern(source: &str) -> Regex {
    Regex::new(source).unwrap_or_else(|error| panic!("{source}: {error}"))
}

static BRACKETS: LazyLock<Regex> = LazyLock::new(|| {
    pattern(r"\[([A-Za-z][A-Za-z0-9_-]*)::[ \t]*((?:\[\[[^\[\]\n]+\]\]|[^\[\]\n])*?)[ \t]*\]")
});
static DATED: LazyLock<[(&str, Regex); 3]> = LazyLock::new(|| {
    [
        (
            "due",
            pattern(r"(?:📅|📆|🗓)\u{fe0f}?[ \t]*(\d{4}-\d{2}-\d{2})"),
        ),
        (
            "completion",
            pattern(r"✅\u{fe0f}?[ \t]*(\d{4}-\d{2}-\d{2})"),
        ),
        (
            "cancelled",
            pattern(r"❌\u{fe0f}?[ \t]*(\d{4}-\d{2}-\d{2})"),
        ),
    ]
});
static PRIORITY: LazyLock<Regex> = LazyLock::new(|| pattern(r"(🔺|⏫|🔼|🔽|⏬)\u{fe0f}?"));

fn priority_name(mark: &str) -> &'static str {
    match mark {
        "🔺" => "highest",
        "⏫" => "high",
        "🔼" => "medium",
        "🔽" => "low",
        _ => "lowest",
    }
}

fn brackets(text: &str) -> Vec<TaskFieldSpan> {
    let found = BRACKETS.captures_iter(text).filter_map(|found| {
        let range = found.get(0)?.range();
        let ahead = text[..range.start].chars().next_back();
        let glued = ahead.is_some_and(|letter| {
            letter == '\\' || letter == '_' || letter.is_ascii_alphanumeric()
        });
        let link = text[range.end..].starts_with('(');
        (!glued && !link).then(|| TaskFieldSpan {
            key: found[1].to_lowercase(),
            value: found[2].to_owned(),
            range,
        })
    });
    found.collect()
}

fn emoji(text: &str) -> Vec<TaskFieldSpan> {
    let dated = DATED.iter().flat_map(|(key, pattern)| {
        pattern.captures_iter(text).filter_map(|found| {
            Some(TaskFieldSpan {
                key: (*key).to_owned(),
                value: found[1].to_owned(),
                range: found.get(0)?.range(),
            })
        })
    });
    let priority = PRIORITY.captures_iter(text).filter_map(|found| {
        Some(TaskFieldSpan {
            key: "priority".to_owned(),
            value: priority_name(&found[1]).to_owned(),
            range: found.get(0)?.range(),
        })
    });
    dated.chain(priority).collect()
}

fn scan(text: &str, limit: usize) -> Vec<TaskFieldSpan> {
    let mut found = brackets(text);
    let marks = emoji(text).into_iter().filter(|mark| {
        let overlaps = |field: &TaskFieldSpan| {
            mark.range.start < field.range.end && field.range.start < mark.range.end
        };
        !found.iter().any(overlaps)
    });
    let marks: Vec<_> = marks.collect();
    found.extend(marks);
    found.retain(|field| field.range.start < limit);
    found.sort_by_key(|field| field.range.start);
    found
}

pub fn find_field(text: &str, limit: usize, key: FieldKey) -> Option<TaskFieldSpan> {
    let mut found = scan(text, limit);
    found.retain(|field| field.key == key.name());
    let bracket = found
        .iter()
        .position(|field| text[field.range.clone()].starts_with('['));
    (!found.is_empty()).then(|| found.swap_remove(bracket.unwrap_or(0)))
}

fn before_blanks(text: &str, end: usize) -> usize {
    text[..end].trim_end_matches([' ', '\t']).len()
}

fn order(key: &str) -> usize {
    let found = ORDER.iter().position(|candidate| *candidate == key);
    found.unwrap_or(ORDER.len())
}

pub fn write_field(text: &str, limit: usize, key: FieldKey, value: &str) -> LineEdit {
    let field = format!("[{}:: {value}]", key.name());
    if let Some(existing) = find_field(text, limit, key) {
        return LineEdit {
            range: existing.range,
            text: field,
        };
    }
    let later = scan(text, limit).into_iter().find(|field| {
        let place = order(&field.key);
        place < ORDER.len() && place > order(key.name())
    });
    let anchor = later.map_or(limit, |field| field.range.start);
    let start = before_blanks(text, anchor);
    let end = if anchor == text.len() { anchor } else { start };
    LineEdit {
        range: start..end,
        text: if start == 0 {
            field
        } else {
            format!("{SEPARATOR}{field}")
        },
    }
}

pub fn remove_field(text: &str, limit: usize, key: FieldKey) -> Option<LineEdit> {
    let existing = find_field(text, limit, key)?;
    let start = before_blanks(text, existing.range.start);
    Some(LineEdit {
        range: start..existing.range.end,
        text: String::new(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn applied(text: &str, edit: LineEdit) -> String {
        let mut text = text.to_owned();
        text.replace_range(edit.range, &edit.text);
        text
    }

    fn written(text: &str, key: FieldKey, value: &str) -> String {
        applied(text, write_field(text, text.len(), key, value))
    }

    #[test]
    fn a_field_is_written_in_order_after_the_text() {
        assert_eq!(
            written("Pay rent ", FieldKey::Due, "2026-01-02"),
            "Pay rent  [due:: 2026-01-02]"
        );
        assert_eq!(
            written("Pay  [due:: 2026-01-02]", FieldKey::Priority, "high"),
            "Pay  [priority:: high]  [due:: 2026-01-02]"
        );
        assert_eq!(written("", FieldKey::Priority, "low"), "[priority:: low]");
    }

    #[test]
    fn an_existing_field_is_replaced_in_place() {
        assert_eq!(
            written("A [due::2026-01-01] b", FieldKey::Due, "2026-02-02"),
            "A [due:: 2026-02-02] b"
        );
        assert_eq!(
            written("A 📅 2026-01-01", FieldKey::Due, "2026-02-02"),
            "A [due:: 2026-02-02]"
        );
        assert_eq!(
            written("A [due:: x](link)", FieldKey::Due, "2026-02-02"),
            "A [due:: x](link)  [due:: 2026-02-02]"
        );
    }

    #[test]
    fn a_field_goes_before_a_moved_marker_and_leaves_with_its_space() {
        let text = "Pay rent **Moved to [[X]]**";
        let edit = write_field(text, 9, FieldKey::Due, "2026-01-02");
        assert_eq!(
            applied(text, edit),
            "Pay rent  [due:: 2026-01-02] **Moved to [[X]]**"
        );
        let text = "Pay  [due:: 2026-01-02] now";
        let edit = remove_field(text, text.len(), FieldKey::Due).unwrap();
        assert_eq!(applied(text, edit), "Pay now");
        assert_eq!(remove_field("Pay", 3, FieldKey::Due), None);
    }
}

use serde_yaml::{Mapping, Value};

pub mod edit;

pub use edit::{existing_frontmatter_key, set_frontmatter_key, set_yaml_key};

pub(crate) const BOM: &str = "\u{feff}";

pub const UNCLOSED: &str = "The properties at the top of this note are not closed with ---";

fn after_opening(markdown: &str) -> Option<&str> {
    let text = markdown.strip_prefix(BOM).unwrap_or(markdown);
    text.strip_prefix("---\n")
        .or_else(|| text.strip_prefix("---\r\n"))
}

fn without_newline(line: &str) -> &str {
    let line = line.strip_suffix('\n').unwrap_or(line);
    line.strip_suffix('\r').unwrap_or(line)
}

pub fn split_frontmatter(markdown: &str) -> (Option<&str>, &str) {
    let unsplit = markdown.strip_prefix(BOM).unwrap_or(markdown);
    let Some(inner) = after_opening(markdown) else {
        return (None, unsplit);
    };
    let mut end = 0;
    for (index, line) in inner.split_inclusive('\n').enumerate() {
        if index > 0 && without_newline(line) == "---" {
            return (
                Some(without_newline(&inner[..end])),
                &inner[end + line.len()..],
            );
        }
        end += line.len();
    }
    (None, unsplit)
}

pub fn has_unclosed_frontmatter(markdown: &str) -> bool {
    let (None, Some(inner)) = (split_frontmatter(markdown).0, after_opening(markdown)) else {
        return false;
    };
    let mut lines = inner.lines().take_while(|line| !line.trim().is_empty());
    let first = lines.find(|line| !line.starts_with('#'));
    first.is_some_and(|line| {
        parse_frontmatter_mapping(Some(line)).is_ok_and(|mapping| !mapping.is_empty())
    })
}

pub fn parse_frontmatter_mapping(yaml: Option<&str>) -> Result<Mapping, String> {
    match yaml {
        None => Ok(Mapping::new()),
        Some(s) if s.trim().is_empty() => Ok(Mapping::new()),
        Some(s) => serde_yaml::from_str::<Mapping>(s).map_err(|e| e.to_string()),
    }
}

pub fn render_frontmatter_mapping_yaml(mapping: &Mapping) -> Result<String, String> {
    serde_yaml::to_string(mapping).map_err(|e| e.to_string())
}

pub fn set_archived(markdown: &str, archived: bool) -> Result<String, String> {
    let (yaml, _) = split_frontmatter(markdown);
    let current = parse_frontmatter_mapping(yaml)?.get("archived").cloned();
    if current.as_ref().is_some_and(|value| !value.is_bool()) {
        return Err("The archived property must be a boolean".into());
    }
    if current.and_then(|value| value.as_bool()).unwrap_or(false) == archived {
        return Ok(markdown.to_string());
    }
    set_frontmatter_key(markdown, "archived", archived.then_some(&Value::Bool(true)))
}

#[cfg(test)]
mod archive_tests {
    use super::{set_archived, split_frontmatter};

    #[test]
    fn a_mark_or_a_missing_end_never_leads_to_a_second_block() {
        for (note, archived) in [
            (
                "\u{feff}---\ntitle: A\n---\nBody\n",
                "\u{feff}---\narchived: true\ntitle: A\n---\nBody\n",
            ),
            (
                "\u{feff}Body\r\n",
                "\u{feff}---\r\narchived: true\r\n---\r\nBody\r\n",
            ),
            ("---\ntitle: A\n---", "---\narchived: true\ntitle: A\n---"),
        ] {
            assert_eq!(set_archived(note, true).as_deref(), Ok(archived));
            let body = split_frontmatter(note).1;
            assert!(note.ends_with(body) && !body.starts_with('\u{feff}'));
        }
        let rule = "---\n\n# Costs\n\nTotal: 10\n";
        assert_eq!(
            set_archived(rule, true),
            Ok(format!("---\narchived: true\n---\n{rule}"))
        );
        for unclosed in [
            "---\ntitle: A\n\nBody\n",
            "\u{feff}---\r\ntags:\r\n  - a\r\nBody",
            "---\n# note\ntitle: A\n--- \nBody\n",
        ] {
            assert!(set_archived(unclosed, true).is_err(), "{unclosed:?}");
        }
    }

    #[test]
    fn preserves_comments_scalars_and_body() {
        let note = "---\ntitle: 'A note' # title\n# keep this\ndescription: |\n  several lines\n  of text\n---\nBody\n";
        let archived = set_archived(note, true).unwrap();
        assert_eq!(archived, note.replacen("---\n", "---\narchived: true\n", 1));
        let restored = set_archived(&archived, false).unwrap();
        assert!(restored.contains(
            "title: 'A note' # title\n# keep this\ndescription: |\n  several lines\n  of text"
        ));
        assert_eq!(split_frontmatter(&restored).1, "Body\n");
    }

    #[test]
    fn retains_empty_frontmatter_before_body_rule() {
        let restored =
            set_archived("---\narchived: true # keep\n---\n---\nbody\n---\n", false).unwrap();
        assert!(restored.contains("# keep"));
        assert_eq!(split_frontmatter(&restored).1, "---\nbody\n---\n");
        assert!(set_archived(&restored, true).is_ok());
    }

    #[test]
    fn archives_leading_thematic_break_without_changing_body() {
        for body in ["---\nA note\n", "---\r\nA note\r\n", "A note\r\nBody\r\n"] {
            let archived = set_archived(body, true).unwrap();
            let newline = if body.contains("\r\n") { "\r\n" } else { "\n" };
            assert_eq!(
                archived,
                format!("---{newline}archived: true{newline}---{newline}{body}")
            );
            assert_eq!(split_frontmatter(&archived).1, body);
            let restored = set_archived(&archived, false).unwrap();
            assert_eq!(split_frontmatter(&restored).1, body);
        }
    }

    #[test]
    fn preserves_crlf_and_rejects_unsafe_rewrites() {
        let note = "---\r\ntitle: Test\r\narchived: false # keep\r\n---\r\nbody";
        assert_eq!(
            set_archived(note, true).unwrap(),
            note.replace("archived: false", "archived: true")
        );
        assert!(set_archived("---\n{title: Test, archived: true}\n---\nbody", false).is_err());
        assert!(set_archived("---\narchived: personal value\n---\nbody", true).is_err());
    }
}

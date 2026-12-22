use std::sync::LazyLock;

use percent_encoding::{percent_decode_str, utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};
use regex::{Captures, Regex};

use crate::rel_path::{join_rel_path, normalize_rel_path, parent_dir};

const FALLBACK_TITLE: &str = "Untitled";
const MAX_TITLE_LENGTH: usize = 80;
const INVALID_FILE_NAME_CHARS: [char; 9] = ['<', '>', ':', '"', '/', '\\', '|', '?', '*'];
const URI: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b';')
    .remove(b'/')
    .remove(b'?')
    .remove(b':')
    .remove(b'@')
    .remove(b'&')
    .remove(b'=')
    .remove(b'+')
    .remove(b'$')
    .remove(b',')
    .remove(b'#');
const EXTERNAL_PREFIXES: [&str; 5] = ["http://", "https://", "mailto:", "tel:", "data:"];

fn pattern(source: &str) -> Regex {
    Regex::new(source).expect("note extraction pattern compiles")
}

static MARKDOWN_LINK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"(!?)\[([^\]\n]*)\]\(([^)\n]+)\)"));
static HEADING: LazyLock<Regex> = LazyLock::new(|| pattern(r"(?m)^#{1,6}\s+(.+)$"));
static WIKI_LINK: LazyLock<Regex> =
    LazyLock::new(|| pattern(r"!?\[\[([^\]\n|#]+)(?:#[^\]\n|]+)?(?:\|([^\]\n]+))?\]\]"));
static INLINE_CODE: LazyLock<Regex> = LazyLock::new(|| pattern(r"`([^`\n]+)`"));
static MARKERS: LazyLock<Regex> = LazyLock::new(|| pattern(r"[*_~>#\s-]+"));
static TITLED_DESTINATION: LazyLock<Regex> = LazyLock::new(|| pattern(r#"^(\S+)(\s+["'].*)$"#));

fn collapsed(text: &str) -> String {
    text.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn title_from(markdown: &str) -> Option<String> {
    let text = MARKDOWN_LINK.replace_all(markdown, "$2");
    let text = WIKI_LINK.replace_all(&text, |found: &Captures| {
        let name = found.get(2).or_else(|| found.get(1));
        name.map_or("", |name| name.as_str()).to_string()
    });
    let text = INLINE_CODE.replace_all(&text, "$1");
    let text = MARKERS.replace_all(&text, " ");
    let title: String = text.trim().chars().take(MAX_TITLE_LENGTH).collect();
    let title = title.trim();
    (!title.is_empty()).then(|| title.to_string())
}

pub fn suggested_note_title(markdown: &str) -> String {
    HEADING
        .captures(markdown)
        .and_then(|heading| title_from(&heading[1]))
        .or_else(|| markdown.lines().find_map(title_from))
        .unwrap_or_else(|| FALLBACK_TITLE.to_string())
}

pub fn extracted_note_title(title: &str) -> String {
    let title = collapsed(&title.replace(INVALID_FILE_NAME_CHARS, " "));
    let title = title.trim_end_matches('.');
    if title.is_empty() {
        FALLBACK_TITLE.to_string()
    } else {
        title.to_string()
    }
}

fn resolved(path: &str) -> Vec<&str> {
    let mut parts = Vec::new();
    for part in path.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop();
            }
            part => parts.push(part),
        }
    }
    parts
}

fn relative_path(from_dir: &str, target: &[&str]) -> String {
    let from = resolved(from_dir);
    let shared = from
        .iter()
        .zip(target)
        .take_while(|(left, right)| left == right)
        .count();
    let mut parts = vec![".."; from.len() - shared];
    parts.extend(&target[shared..]);
    if parts.is_empty() {
        target.last().unwrap_or(&"").to_string()
    } else {
        parts.join("/")
    }
}

struct Destination<'a> {
    path: &'a str,
    suffix: String,
    is_wrapped: bool,
}

impl<'a> Destination<'a> {
    fn parse(raw: &'a str) -> Self {
        let raw = raw.trim();
        let wrapped = raw.strip_prefix('<').and_then(|rest| rest.split_once('>'));
        let titled = TITLED_DESTINATION
            .captures(raw)
            .and_then(|found| Some((found.get(1)?.as_str(), found.get(2)?.as_str())));
        let (value, rest) = wrapped.or(titled).unwrap_or((raw, ""));
        let path_end = value.find('#').unwrap_or(value.len());
        Self {
            path: &value[..path_end],
            suffix: format!("{}{rest}", &value[path_end..]),
            is_wrapped: wrapped.is_some(),
        }
    }

    fn is_in_space(&self) -> bool {
        let path = self.path.trim().to_lowercase();
        !path.is_empty()
            && !EXTERNAL_PREFIXES
                .iter()
                .any(|prefix| path.starts_with(prefix))
    }
}

pub fn rebase_markdown_links(markdown: &str, source_path: &str, destination_dir: &str) -> String {
    let source_path = normalize_rel_path(source_path);
    let source_dir = parent_dir(&source_path);
    let destination_dir = normalize_rel_path(destination_dir);
    if source_dir == destination_dir {
        return markdown.to_string();
    }
    MARKDOWN_LINK
        .replace_all(markdown, |found: &Captures| {
            let destination = Destination::parse(&found[3]);
            if !destination.is_in_space() {
                return found[0].to_string();
            }
            let decoded = percent_decode_str(destination.path)
                .decode_utf8()
                .map_or_else(|_| destination.path.to_string(), |path| path.into_owned())
                .replace('\\', "/");
            let absolute = if decoded.starts_with('/') {
                decoded
            } else {
                format!("{source_dir}/{decoded}")
            };
            let path = relative_path(&destination_dir, &resolved(&absolute));
            let path = utf8_percent_encode(&path, URI);
            let target = if destination.is_wrapped {
                format!("<{path}>{}", destination.suffix)
            } else {
                format!("{path}{}", destination.suffix)
            };
            format!("{}[{}]({target})", &found[1], &found[2])
        })
        .into_owned()
}

pub fn extracted_note_path(file_name: &str, destination_dir: &str) -> String {
    join_rel_path(&[destination_dir, file_name])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn suggests_a_title_from_the_selection() {
        assert_eq!(
            suggested_note_title("text\n## The *big* [plan](a.md)"),
            "The big plan"
        );
        assert_eq!(
            suggested_note_title("\n- See [[Work/x|Ada]] `now`"),
            "See Ada now"
        );
        assert_eq!(suggested_note_title("---"), "Untitled");
        assert_eq!(extracted_note_title("a/b: c..."), "a b c");
        assert_eq!(extracted_note_title("?"), "Untitled");
    }

    #[test]
    fn links_keep_working_from_the_new_folder() {
        let markdown = "[a](b%20c.md#Top) ![i](<../img/x y.png>) [w](https://x.com) [s](#here) [t](d.md \"T\")";
        assert_eq!(
            rebase_markdown_links(markdown, "Work/note.md", "Other/Deep"),
            "[a](../../Work/b%20c.md#Top) ![i](<../../img/x%20y.png>) [w](https://x.com) [s](#here) [t](../../Work/d.md \"T\")"
        );
        assert_eq!(
            rebase_markdown_links(markdown, "Work/note.md", "Work"),
            markdown
        );
        assert_eq!(extracted_note_path("Plan.md", "/Work/"), "Work/Plan.md");
    }
}

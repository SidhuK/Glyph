use percent_encoding::{utf8_percent_encode, AsciiSet, NON_ALPHANUMERIC};

const QUERY_VALUE: &AsciiSet = &NON_ALPHANUMERIC
    .remove(b'-')
    .remove(b'_')
    .remove(b'.')
    .remove(b'!')
    .remove(b'~')
    .remove(b'*')
    .remove(b'\'')
    .remove(b'(')
    .remove(b')')
    .remove(b'/');

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum NoteLinkError {
    #[error("No space is open.")]
    NoSpace,
    #[error("Note path is empty.")]
    EmptyPath,
}

pub fn build_note_deeplink(space_path: &str, rel_path: &str) -> Result<String, NoteLinkError> {
    let space = space_path.trim();
    let path = rel_path.trim().replace('\\', "/");
    let path = path.trim_start_matches('/');
    if space.is_empty() {
        return Err(NoteLinkError::NoSpace);
    }
    if path.is_empty() {
        return Err(NoteLinkError::EmptyPath);
    }
    Ok(format!(
        "glyph://open/note?space={}&path={}",
        utf8_percent_encode(space, QUERY_VALUE),
        utf8_percent_encode(path, QUERY_VALUE)
    ))
}

pub fn is_glyph_deeplink(href: &str) -> bool {
    href.trim()
        .get(..6)
        .is_some_and(|scheme| scheme.eq_ignore_ascii_case("glyph:"))
}

pub fn is_same_space_path(left: &str, right: &str) -> bool {
    let normalize = |path: &str| path.replace('\\', "/").trim_end_matches('/').to_string();
    !left.is_empty() && normalize(left) == normalize(right)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::deeplink::{parse_deeplink_url, DeeplinkAction};

    #[test]
    fn builds_a_canonical_note_url_with_encoded_query_values() {
        let url = build_note_deeplink("/Users/me/My Vault", "notes/hello world.md").unwrap();
        assert!(url.starts_with("glyph://open/note?"));
        assert!(url.contains("space="));
        assert!(url.contains("path="));
        assert!(url.contains("hello%20world.md"));
        assert!(url.contains("My%20Vault"));
    }

    #[test]
    fn normalizes_leading_slashes_and_backslashes_in_the_note_path() {
        let url = build_note_deeplink("/space", "\\notes\\a.md").unwrap();
        assert!(url.contains("path=notes/a.md"));
    }

    #[test]
    fn rejects_an_empty_space_or_path() {
        assert_eq!(build_note_deeplink("", "a.md"), Err(NoteLinkError::NoSpace));
        assert_eq!(
            build_note_deeplink("/space", ""),
            Err(NoteLinkError::EmptyPath)
        );
    }

    #[test]
    fn detects_the_glyph_scheme_case_insensitively() {
        assert!(is_glyph_deeplink("glyph://open/note?space=/x&path=a.md"));
        assert!(is_glyph_deeplink("GLYPH://search?space=/x&q=hi"));
        assert!(!is_glyph_deeplink("https://example.com"));
        assert!(!is_glyph_deeplink("file:///tmp/a.md"));
    }

    #[test]
    fn reads_back_the_link_it_builds() {
        let root = std::env::temp_dir().canonicalize().unwrap();
        let url = build_note_deeplink(root.to_str().unwrap(), "été & co/a+b?.md").unwrap();
        match parse_deeplink_url(&url).unwrap() {
            DeeplinkAction::OpenNote { path, .. } => assert_eq!(path, "été & co/a+b?.md"),
            action => panic!("unexpected action {action:?}"),
        }
    }

    #[test]
    fn compares_space_paths_like_the_file_system() {
        assert!(is_same_space_path("/a/Notes/", "/a/Notes"));
        assert!(!is_same_space_path("/a/notes", "/a/Notes"));
        assert!(!is_same_space_path("", ""));
    }
}

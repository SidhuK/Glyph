use std::sync::LazyLock;

use regex::Regex;

static IMPORTS: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)@import[^;]*;?").expect("import pattern is valid"));
static ADDRESSES: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)(?:url|src|image|image-set|-webkit-image-set)\s*\([^)]*\)?"#)
        .expect("address pattern is valid")
});
static POSITIONS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)position\s*:\s*(?:fixed|sticky)").expect("position pattern is valid")
});

pub(super) fn local_css(css: &str) -> String {
    let css = css.replace(['<', '\\'], "");
    let css = IMPORTS.replace_all(&css, "");
    let css = POSITIONS.replace_all(&css, "position: static");
    ADDRESSES.replace_all(&css, "none").into_owned()
}

pub(super) fn declaration<'a>(style: &'a str, name: &str) -> Option<&'a str> {
    let declarations = style.split(';').filter_map(|part| part.split_once(':'));
    let mut found = declarations.filter(|(known, _)| known.trim().eq_ignore_ascii_case(name));
    found.next_back().map(|(_, value)| value.trim())
}

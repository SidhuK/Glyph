use std::sync::LazyLock;

use markraft_commonmark::html::{
    HtmlParser, HtmlRule, HtmlTarget, commonmark_html_rules, html_match_fn,
};
use markraft_commonmark::{HouseStyleHandle, schema as md};
use markraft_core::Slice;
use regex::Regex;

use super::markdown::schema;

const COLOR_ATTR: &str = "data-glyph-color";
const SCHEMES: [&str; 6] = ["http", "https", "mailto", "tel", "obsidian", "file"];

static CELL_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)<t[dh]\b[^>]*>").expect("cell pattern compiles"));
static CELL_SPAN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?i)\s(?:col|row)span\s*=\s*(?:"[^"]*"|'[^']*'|[^\s>]+)"#)
        .expect("cell span pattern compiles")
});

fn leads_nowhere(target: HtmlTarget<'_>) -> bool {
    let href = target.attr("href").unwrap_or_default().trim();
    if href.is_empty() || href.starts_with(['/', '#']) {
        return true;
    }
    href.split_once(':').is_some_and(|(scheme, _)| {
        !scheme.contains(['/', '?', '#']) && !SCHEMES.contains(&scheme.to_lowercase().as_str())
    })
}

pub fn read(html: &str, house: &HouseStyleHandle) -> Option<Slice> {
    let raw = HtmlRule::RawInline {
        node_type: md::RAW_INLINE.to_string(),
    };
    let is_colored = html_match_fn(|target| target.attr(COLOR_ATTR).is_some());
    let rules = commonmark_html_rules(house)
        .overriding("a", html_match_fn(leads_nowhere), HtmlRule::Inline)
        .overriding("span", is_colored, raw)
        .fallback(HtmlRule::Inline);
    let html = CELL_TAG.replace_all(html, |tag: &regex::Captures<'_>| {
        CELL_SPAN.replace_all(&tag[0], "").into_owned()
    });
    HtmlParser::new(schema().clone(), rules, house.clone())
        .parse_fragment(&html)
        .ok()
        .filter(|slice| !slice.is_empty())
}

#[cfg(test)]
mod tests {
    use markraft_core::kind::Codecs;

    use super::super::codecs::NoteCodecs;

    fn pasted(html: &str) -> String {
        let codecs = NoteCodecs::default();
        let slice = codecs.from_html(html).unwrap();
        codecs.to_markup(&slice).unwrap()
    }

    #[test]
    fn a_web_page_leaves_its_own_styling_behind() {
        assert_eq!(
            pasted(
                "<p>a <span style=\"color:#00f\" class=\"k\">b</span> <font color=\"red\">c</font></p>"
            ),
            "a b c"
        );
        assert_eq!(
            pasted(
                "<b style=\"font-weight:normal\" id=\"docs-internal-guid-1\"><p><span style=\"font-weight:700;color:#000\">Bold</span><span style=\"font-weight:400\"> it</span></p></b>"
            ),
            "**Bold** it"
        );
        assert_eq!(
            pasted("<p>a <button>Copy</button><iframe></iframe></p>"),
            "a Copy"
        );
    }

    #[test]
    fn meaning_is_kept() {
        assert_eq!(
            pasted("<h2>Head</h2><ul><li>one</li><li><input type=checkbox checked> two</li></ul>"),
            "## Head\n\n- one\n- [x] two"
        );
        assert_eq!(
            pasted("<p>H<sub>2</sub>O <kbd>K</kbd> <u>u</u></p>"),
            "H<sub>2</sub>O <kbd>K</kbd> <u>u</u>"
        );
        let color = "<span data-glyph-color=\"red\" style=\"color:red\">a</span> b";
        assert_eq!(pasted(color), color);
    }

    #[test]
    fn a_table_with_joined_cells_is_still_a_table() {
        let table = "<table class=k><tr><th colspan=2>a</th><th>c</th></tr><tr><td>1</td><td>2</td><td>3</td></tr></table>";
        assert_eq!(
            pasted(table),
            "| a   | c   |     |\n| --- | --- | --- |\n| 1   | 2   | 3   |"
        );
    }

    #[test]
    fn links_that_only_worked_on_the_page_become_text() {
        let links = "<a href=\"javascript:alert(1)\">a</a> <a href=\"/b\">b</a> <a href=\"https://e.com\">c</a>";
        assert_eq!(pasted(links), "a b [c](https://e.com)");
    }

    #[test]
    fn coloured_markdown_source_is_read_as_markdown() {
        let codecs = NoteCodecs::default();
        let source = "# Title\n\n- a\n  - b\n**x**";
        let shown = "<div style=\"white-space: pre;\"><div><span style=\"color:#00f\"># Title</span></div><br><div>- a</div><div>  - b</div><div>**x**</div></div>";
        assert!(codecs.is_markup_source(source, &codecs.from_html(shown).unwrap()));
        let page = codecs.from_html("<h1>Title</h1><p>- a</p>").unwrap();
        assert!(!codecs.is_markup_source("Title\n- a", &page));
    }
}

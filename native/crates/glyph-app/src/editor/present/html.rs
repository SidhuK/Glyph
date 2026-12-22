use std::sync::LazyLock;

use regex::Regex;

pub const TOC_MARKER: &str = "<!-- glyph:toc -->";

static DETAILS: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^ {0,3}<details([\s/][^>]*)?>").expect("valid details pattern")
});
static DETAILS_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)</?details(?:[\s/][^>]*)?>").expect("valid details tags"));
static SUMMARY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?is)<summary(?:[\s/][^>]*)?>(.*?)</summary\s*>").expect("valid summary pattern")
});
static OPEN: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\sopen(?:[\s=/>]|$)").expect("valid open pattern"));
static QUOTED: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r#""[^"]*"|'[^']*'"#).expect("valid quote pattern"));
static ANY_TAG: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<[^>]*>").expect("valid tag pattern"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Details {
    pub summary: String,
    pub open: bool,
    pub body: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HtmlBlock {
    Comment,
    Toc,
    DetailsOpen(Details),
    DetailsClose,
    DetailsWhole(Details),
    Other,
}

fn plain_text(html: &str) -> String {
    let text = ANY_TAG.replace_all(html, "");
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
        .trim()
        .to_owned()
}

fn depth_change(text: &str) -> i32 {
    DETAILS_TAG
        .find_iter(text)
        .map(|tag| {
            if tag.as_str().starts_with("</") {
                -1
            } else {
                1
            }
        })
        .sum()
}

pub fn classify(source: &str) -> HtmlBlock {
    let trimmed = source.trim();
    if trimmed.eq_ignore_ascii_case(TOC_MARKER) {
        return HtmlBlock::Toc;
    }
    if trimmed.starts_with("<!--") {
        return HtmlBlock::Comment;
    }
    if let Some(captures) = DETAILS.captures(source) {
        let attributes = captures.get(1).map_or("", |text| text.as_str());
        let rest = &source[captures.get(0).map_or(0, |tag| tag.end())..];
        let summary = SUMMARY.captures(rest);
        let mut body = match summary.as_ref().and_then(|found| found.get(0)) {
            Some(found) => format!("{}{}", &rest[..found.start()], &rest[found.end()..]),
            None => rest.to_owned(),
        };
        let summary = summary
            .and_then(|found| found.get(1))
            .map(|text| plain_text(text.as_str()))
            .unwrap_or_default();
        let open = OPEN.is_match(&QUOTED.replace_all(attributes, ""));
        let whole = depth_change(source) == 0;
        if whole && let Some(close) = body.to_ascii_lowercase().rfind("</details") {
            body.truncate(close);
        }
        let details = Details {
            summary,
            open,
            body: body.trim().to_owned(),
        };
        return if whole {
            HtmlBlock::DetailsWhole(details)
        } else {
            HtmlBlock::DetailsOpen(details)
        };
    }
    if trimmed.to_ascii_lowercase().starts_with("</details") {
        return HtmlBlock::DetailsClose;
    }
    HtmlBlock::Other
}

pub fn with_details_open(source: &str, open: bool) -> Option<String> {
    let captures = DETAILS.captures(source)?;
    let tag = captures.get(0)?;
    let attributes = captures.get(1).map_or("", |text| text.as_str());
    let kept = attributes.trim_end_matches('/').trim_end();
    let changed = if open {
        format!("<details open{kept}>")
    } else {
        let bare = Regex::new(r#"(?i)\sopen(\s*=\s*("[^"]*"|'[^']*'|[^\s"'>]+))?"#).ok()?;
        format!("<details{}>", bare.replace(kept, ""))
    };
    let indent = tag.as_str().len() - tag.as_str().trim_start().len();
    Some(format!(
        "{}{changed}{}",
        &tag.as_str()[..indent],
        &source[tag.end()..]
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_parts_of_a_details_block() {
        let opening = classify("<details open>\n<summary>More <b>detail</b></summary>");
        let HtmlBlock::DetailsOpen(details) = opening else {
            panic!("{opening:?}");
        };
        assert_eq!(
            (details.summary.as_str(), details.open),
            ("More detail", true)
        );
        let whole = classify("<details>\n<summary>A</summary>\nBody\n</details>");
        let HtmlBlock::DetailsWhole(details) = whole else {
            panic!("{whole:?}");
        };
        assert_eq!((details.body.as_str(), details.open), ("Body", false));
        assert_eq!(classify("</details>"), HtmlBlock::DetailsClose);
        assert_eq!(classify("<!-- Glyph:TOC -->"), HtmlBlock::Toc);
        assert_eq!(classify("<!-- x -->"), HtmlBlock::Comment);
        assert_eq!(classify("<div>x</div>"), HtmlBlock::Other);
    }

    #[test]
    fn folding_changes_only_the_open_attribute() {
        let folded = "<details class=\"a\">\n<summary>S</summary>";
        let opened = with_details_open(folded, true).unwrap();
        assert_eq!(opened, "<details open class=\"a\">\n<summary>S</summary>");
        assert_eq!(with_details_open(&opened, false).unwrap(), folded);
    }
}

#![cfg(any(test, target_os = "macos"))]

use gpui::{Hsla, Rgba};
use serde::Deserialize;

const RULES: &str = "default-src 'none'; script-src 'unsafe-inline'; style-src 'unsafe-inline'; \
img-src data: blob:; font-src data:; media-src data: blob:; connect-src 'none'; form-action 'none'";
const REPORTER: &str = include_str!("reporter.js");
pub const HANDLER: &str = "glyphEmbed";

#[derive(Debug, PartialEq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum Told {
    Height(f32),
    Failed(String),
}

fn css(color: Hsla) -> String {
    let color = Rgba::from(color);
    let [red, green, blue] = [color.r, color.g, color.b].map(|part| (part * 255.).round());
    format!("rgb({red}, {green}, {blue})")
}

pub fn document(source: &str, ink: Hsla, paper: Hsla) -> String {
    let (ink, paper) = (css(ink), css(paper));
    format!(
        "<!doctype html><html><head><meta charset=\"utf-8\">\
<meta http-equiv=\"Content-Security-Policy\" content=\"{RULES}\">\
<style>html, body {{ margin: 0; padding: 0; background: {paper}; overflow: hidden; }} \
body {{ font: 14px system-ui, sans-serif; color: {ink}; }}</style>\
<script>{REPORTER}</script></head><body>{source}</body></html>"
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rules_come_before_anything_the_note_wrote() {
        let page = document("<script>go()</script>", gpui::black(), gpui::white());
        let (rules, script) = (page.find(RULES).unwrap(), page.find("go()").unwrap());
        assert!(rules < script);
        assert!(!RULES.contains("http") && RULES.contains("connect-src 'none'"));
        assert!(page.contains("background: rgb(255, 255, 255)"));
        assert!(REPORTER.contains(HANDLER));
    }

    #[test]
    fn reports_are_read() {
        let read = |text| serde_json::from_str::<Told>(text).ok();
        assert_eq!(read(r#"{"height":12.5}"#), Some(Told::Height(12.5)));
        let failed = Told::Failed("no".to_owned());
        assert_eq!(read(r#"{"failed":"no"}"#), Some(failed));
        assert_eq!(read(r#"{"open":"x"}"#), None);
    }
}

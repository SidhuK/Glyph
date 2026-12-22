//! What the vendored codec was taught for Glyph's notes: task statuses and
//! named colours.

use markraft_commonmark::{SourceDocument, commonmark_schema, from_markdown, to_markdown};
use markraft_core::Fragment;

#[test]
fn a_box_keeps_whatever_status_it_holds() {
    for source in [
        "- [/] doing",
        "- [-] dropped\n- [ ] open",
        "1. [>] sent\n2. [x] done",
        "- [é] x",
    ] {
        let schema = commonmark_schema();
        let doc = from_markdown(&schema, source).expect("valid Markdown");
        assert_eq!(to_markdown(&schema, &doc), source);
    }
}

#[test]
fn a_box_is_patched_in_place_whatever_it_holds() {
    let schema = commonmark_schema();
    let source =
        SourceDocument::parse(&schema, "*   [/]  doing\r\n*   [X] done\r\n").expect("valid");
    let doc = source.document().clone();
    let list = doc.child(0).clone();
    let item = list.child(0).clone();
    let done = item.with_attrs(item.attrs().with("checked", true).with("status", ""));
    let list = list.copy(Fragment::from_nodes([done, list.child(1).clone()]));
    let edited = doc.copy(Fragment::from_nodes([list]));
    assert_eq!(
        source.render(&schema, &edited).expect("a render"),
        "*   [x]  doing\r\n*   [X] done\r\n"
    );
}

#[test]
fn a_named_color_is_a_style_with_its_tags_concealed() {
    let schema = commonmark_schema();
    let source = "a <span data-glyph-color=\"red\" style=\"color: var(--x)\">b</span> <mark data-glyph-highlight=\"blue\" style=\"\">c</mark>";
    let doc = from_markdown(&schema, source).expect("valid Markdown");
    assert_eq!(to_markdown(&schema, &doc), source);
    let color = |text: &str, mark: &str| {
        let ty = schema.mark_id(mark).expect("a mark");
        doc.child(0).children().find_map(|node| {
            (node.text() == Some(text))
                .then(|| node.marks().iter().find(|mark| mark.ty == ty).cloned())
                .flatten()
                .and_then(|mark| mark.attrs.get("color")?.as_str().map(str::to_owned))
        })
    };
    assert_eq!(color("b", "text_color").as_deref(), Some("red"));
    assert_eq!(color("c", "highlight").as_deref(), Some("blue"));
}

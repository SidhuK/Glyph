use super::{document, main_part, picture, print_html, printed, PictureFormat, Pictures};

#[test]
fn plain_notes_become_plain_pages() {
    let html = printed("---\ntags: [a]\n---\n# One\n\nText with **bold** and `a < b`.\n");
    assert!(html.contains("One</h1>"), "{html}");
    assert!(
        html.contains("<strong>bold</strong> and <code>a &lt; b</code>."),
        "{html}"
    );
    assert!(!html.contains("tags"), "{html}");
}

#[test]
fn the_title_is_the_name_of_the_note() {
    let named = |path| super::ExportDocument::read("x", path).unwrap().title;
    assert_eq!(named("Notes/My note.md"), "My note");
    assert_eq!(named(""), "Glyph Print");
    let html = print_html(
        &super::ExportDocument::read("x", "a <b>.md").unwrap(),
        &Pictures::new(),
    );
    assert!(html.contains("<title>a &lt;b&gt;</title>"), "{html}");
}

#[test]
fn callouts_and_tasks_are_recognised() {
    let html = printed("> [!warning] Mind\n> body\n\n- [x] done\n- [ ] open\n");
    assert!(html.contains("glyph-print-callout-warning"), "{html}");
    assert!(
        html.contains("Mind") && !html.contains("[!warning]"),
        "{html}"
    );
    assert_eq!(html.matches("glyph-print-task").count(), 2, "{html}");
    assert_eq!(html.matches(" checked").count(), 1, "{html}");
}

#[test]
fn links_in_the_note_lead_to_its_headings() {
    let html =
        printed("## Part Two\n\n[a](#part-two) [[My note#Part Two]] [[Other]] [b](Other.md)");
    assert_eq!(html.matches("href=\"#part-two\"").count(), 2, "{html}");
    assert_eq!(html.matches("href=").count(), 2, "{html}");
    assert!(
        html.contains("<a>Other</a>") && html.contains("<a>b</a>"),
        "{html}"
    );
}

#[test]
fn wiki_links_in_code_stay_as_written() {
    let html = printed("`[[Welcome]]`\n\n```\n[[Welcome]] ==x== $a$\n```\n");
    assert_eq!(html.matches("[[Welcome]]").count(), 2, "{html}");
    assert!(html.contains("==x== $a$"), "{html}");
}

#[test]
fn footnotes_are_numbered_and_linked_both_ways() {
    let html = printed("One[^b] two[^a] one[^b].\n\n[^a]: First.\n[^b]: Second.\n");
    assert_eq!(
        html.matches("href=\"#glyph-footnote-1\"").count(),
        2,
        "{html}"
    );
    assert_eq!(
        html.matches("id=\"glyph-footnote-mark-1\"").count(),
        1,
        "{html}"
    );
    let (_, notes) = html.split_once("glyph-print-footnotes").unwrap();
    assert!(notes.find("Second.") < notes.find("First."), "{notes}");
}

#[test]
fn a_footnote_nobody_mentions_is_still_printed() {
    assert!(printed("Text.\n\n[^lost]: Not lost.\n").contains("Not lost."));
}

#[test]
fn formulas_and_diagrams_are_pictures_and_fall_back_to_their_source() {
    let markdown = "Cost $x^2$ is $5.\n\n$$\ny\n$$\n\n```mermaid\ngraph TD\n A-->B\n```\n";
    let html = printed(markdown);
    assert_eq!(
        html.matches("<img src=\"data:image/png;base64,").count(),
        3,
        "{html}"
    );
    assert!(
        html.contains("glyph-print-diagram") && html.contains("is $5."),
        "{html}"
    );
    let bare = print_html(&document(markdown), &Pictures::new());
    let bare = main_part(&bare);
    assert!(bare.contains("x^2") && bare.contains("A--&gt;B"), "{bare}");
}

#[test]
fn pictures_keep_their_asked_width_and_missing_ones_their_name() {
    let html = printed("<img src=\"a.png\" width=\"120\" alt=\"small\"> ![](x/missing.png)");
    assert!(
        html.contains("alt=\"small\" style=\"width: 120px;\""),
        "{html}"
    );
    assert!(html.contains("[missing.png]"), "{html}");
}

#[test]
fn wide_tables_are_marked() {
    let row = "| a ".repeat(20) + "|\n";
    let html = printed(&format!("{row}{}|\n{row}", "|---".repeat(20)));
    assert!(html.contains("glyph-print-wide"), "{html}");
    assert!(!printed("| a |\n|:-:|\n| b |\n").contains("glyph-print-wide"));
}

#[test]
fn a_note_of_a_megabyte_is_read_in_a_moment() {
    let part = "## Head\n\nSome **text** with [a](#head), `code` and $x$.\n\n- one\n  - two\n\n";
    let note = part.repeat(1_100_000 / part.len());
    let started = std::time::Instant::now();
    let document = document(&note);
    let mut pictures = Pictures::new();
    for source in document.picture_sources() {
        pictures.insert(source, picture(PictureFormat::Png, 9., 9.));
    }
    assert!(print_html(&document, &pictures).len() > note.len());
    super::docx_bytes(&document, &pictures).unwrap();
    assert!(started.elapsed().as_secs() < 30);
}

#[test]
fn repeated_headings_have_their_own_ids() {
    let html = printed("# A\n\n# A\n\n# A-1\n\n# !\n\n# !\n\n[x](#a-2)\n");
    for id in ["\"a\"", "\"a-1\"", "\"a-1-1\"", "\"-1\"", "\"-2\""] {
        assert_eq!(
            html.matches(&format!("id={id}")).count(),
            1,
            "{id} in {html}"
        );
    }
}

#[test]
fn right_to_left_lists_and_tables_are_turned_around() {
    let html = printed("- عنصر\n\ntext\n\n- item\n\n| عنصر |\n|---|\n| a |\n");
    assert!(
        html.contains("<ul dir=\"rtl\">") && html.contains("<ul>"),
        "{html}"
    );
    assert!(html.contains("<table dir=\"rtl\">"), "{html}");
}

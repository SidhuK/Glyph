use super::*;

fn text_of(row: &NoteDiffRow) -> String {
    match row {
        NoteDiffRow::Fold { count } => format!("fold {count}"),
        NoteDiffRow::Line { kind, cells, .. } => {
            let text: Vec<String> = cells
                .iter()
                .map(|cell| cell.iter().map(|segment| segment.text.as_str()).collect())
                .collect();
            format!("{kind:?} {}", text.join("|"))
        }
    }
}

#[test]
fn keeps_the_leading_heading_in_preview_content() {
    let text = "---\ntitle: My Note\n---\n# Heading Title\nBody";
    assert_eq!(note_preview_content(text), "# Heading Title\nBody");
}

#[test]
fn normalizes_crlf_and_strips_frontmatter_from_content() {
    let text = "---\r\ntitle: Win\r\n---\r\nLine 1\r\nLine 2";
    assert_eq!(note_preview_content(text), "Line 1\nLine 2");
}

#[test]
fn truncates_preview_content_to_the_first_twenty_lines() {
    let lines: Vec<String> = (1..=25).map(|line| format!("line-{line}")).collect();
    let preview = note_preview_content(&lines.join("\n"));
    let preview_lines: Vec<&str> = preview.split('\n').collect();
    assert_eq!(preview_lines.len(), 21);
    assert_eq!(preview_lines[0], "line-1");
    assert_eq!(preview_lines[19], "line-20");
    assert_eq!(preview_lines[20], "…");
    assert_eq!(
        note_preview_content(&lines[..20].join("\n")),
        lines[..20].join("\n")
    );
}

#[test]
fn splits_yaml_frontmatter_from_the_body() {
    let markdown = "---\ntitle: X\n---\n\nBody";
    let (frontmatter, body) = split_yaml_frontmatter(markdown);
    assert!(frontmatter.as_deref().unwrap().contains("title: X"));
    assert_eq!(body, "\nBody");
    assert_eq!(split_yaml_frontmatter("Body"), (None, "Body".into()));
}

#[test]
fn builds_plain_text_from_markdown() {
    let markdown = "---\na: b\n---\n```\ncode\n```\n## A **bold** [link](x.md)\n- [ ] Task\n";
    assert_eq!(markdown_preview_snippet(markdown, 1), "A bold link");
    assert_eq!(markdown_preview_snippet(markdown, 2), "A bold link Task");
    assert_eq!(
        inline_markdown_text("![a](b.png) [[Plan|the plan]] `x` **y** _z_ ~~q~~"),
        "a the plan x y z q"
    );
    assert_eq!(
        inline_markdown_text("Link by typing `[[`, like [[My Note]] or `a_b_c` in **`x`**"),
        "Link by typing [[, like My Note or a_b_c in x"
    );
    assert_eq!(count_words("  one two\nthree "), 3);
}

#[test]
fn finds_the_first_image_in_document_order() {
    let direct = |url: &str| Some(NoteImageRef::Direct(url.to_string()));
    let link = |href: &str| Some(NoteImageRef::MarkdownLink(href.to_string()));
    assert_eq!(first_image_ref("Text ![[Note]] only"), None);
    assert_eq!(
        first_image_ref("![x](a.png \"Title\") ![[b.png|200]]"),
        link("a.png")
    );
    assert_eq!(
        first_image_ref("![[b.png|200]] ![x](a.png)"),
        Some(NoteImageRef::WikiLink("b.png".into()))
    );
    assert_eq!(
        first_image_ref("![x][ref]\n\n[ref]: <c d.jpg>"),
        link("c d.jpg")
    );
    assert_eq!(
        first_image_ref("<img alt='x' src='https://example.com/a'>"),
        direct("https://example.com/a")
    );
    assert_eq!(
        first_image_ref("See https://example.com/a.png?w=1"),
        direct("https://example.com/a.png?w=1")
    );
}

#[test]
fn diffs_words_in_any_script() {
    let segments = diff_words("ship the plan", "ship a plan").unwrap();
    let kinds: Vec<_> = segments
        .iter()
        .map(|segment| (segment.kind, segment.text.as_str()))
        .collect();
    assert_eq!(
        kinds,
        [
            (DiffSegmentKind::Same, "ship "),
            (DiffSegmentKind::Delete, "the"),
            (DiffSegmentKind::Add, "a"),
            (DiffSegmentKind::Same, " plan"),
        ]
    );
    let han = diff_words("日本語", "日本人").unwrap();
    assert_eq!(han[0].text, "日本");
}

#[test]
fn reads_a_note_diff_with_folds_and_in_place_changes() {
    let mut diff = String::from("diff --git a/a.md b/a.md\n@@ -1,12 +1,12 @@\n");
    for line in 1..=8 {
        diff.push_str(&format!(" line {line}\n"));
    }
    diff.push_str("-- [ ] Write the plan\n+- [ ] Write the short plan\n");
    diff.push_str(" | a | b |\n |---|---|\n ```\n # code\n ```\n");
    let parsed = parse_note_diff(&diff);
    assert!(!parsed.created);
    let rows: Vec<String> = parsed.rows.iter().map(text_of).collect();
    assert_eq!(
        rows,
        [
            "fold 5",
            "Context line 6",
            "Context line 7",
            "Context line 8",
            "Change Write the short plan",
            "Context a|b",
            "Context ```",
            "fold 2",
        ]
    );
}

#[test]
fn reads_replaced_lines_as_removed_and_added() {
    let diff = "new file mode 100644\n@@ -1 +1 @@\n-Old words here\n+Entirely different text";
    let parsed = parse_note_diff(diff);
    assert!(parsed.created);
    let rows: Vec<String> = parsed.rows.iter().map(text_of).collect();
    assert_eq!(
        rows,
        ["Delete Old words here", "Add Entirely different text"]
    );
}

#[test]
fn a_preview_reads_only_the_start_of_a_very_long_line() {
    let long = "word ".repeat(300_000);
    assert_eq!(inline_markdown_text(&long), long[..4_000].trim());
}

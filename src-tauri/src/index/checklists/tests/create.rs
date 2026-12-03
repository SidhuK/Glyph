use super::super::create::{canonical_task_block, insert_task_block};

const LINE: &str = "- [ ] New";

fn insert(markdown: &str) -> (String, usize) {
    let (next, start) = insert_task_block(markdown, &[LINE.to_string()]);
    assert!(next[start..].starts_with(LINE));
    (next, start)
}

#[test]
fn canonical_line_writes_priority_then_due() {
    assert_eq!(
        canonical_task_block(" Send mockups #web ", Some(2), Some("2026-11-28"), None),
        ["- [ ] Send mockups #web  [priority:: medium]  [due:: 2026-11-28]"]
    );
    assert_eq!(
        canonical_task_block("Plain", None, None, Some("  ")),
        ["- [ ] Plain"]
    );
}

#[test]
fn description_becomes_a_nested_bullet_using_the_note_newline() {
    let block = canonical_task_block("Pack", None, None, Some(" Check the reserve card "));
    assert_eq!(block, ["- [ ] Pack", "  - Check the reserve card"]);
    assert_eq!(
        insert_task_block("- [ ] a\r\n", &block).0,
        "- [ ] a\r\n- [ ] Pack\r\n  - Check the reserve card\r\n"
    );
}

#[test]
fn appends_after_a_list_or_with_a_blank_line_after_prose() {
    assert_eq!(insert("- [ ] a\n").0, "- [ ] a\n- [ ] New\n");
    assert_eq!(insert("Some text\n\n\n").0, "Some text\n\n- [ ] New\n\n\n");
    assert_eq!(insert("Some text").0, "Some text\n\n- [ ] New\n");
    assert_eq!(insert("").0, "- [ ] New\n");
    assert_eq!(insert("# Title\r\n").0, "# Title\r\n- [ ] New\r\n");
}

#[test]
fn inserts_at_the_end_of_an_existing_tasks_section() {
    let markdown = "# Day\n\n## Tasks\n\n- [ ] a\n  - [ ] b\n\n## Notes\n\n```\n## Tasks\n```\n";
    assert_eq!(
        insert(markdown).0,
        "# Day\n\n## Tasks\n\n- [ ] a\n  - [ ] b\n- [ ] New\n\n## Notes\n\n```\n## Tasks\n```\n"
    );
    assert_eq!(
        insert("## tasks ##\n\n### Sub\ntext\n# Next\n").0,
        "## tasks ##\n\n### Sub\ntext\n\n- [ ] New\n# Next\n"
    );
    assert_eq!(insert("## Tasks\n").0, "## Tasks\n- [ ] New\n");
}

#[test]
fn ignores_tasks_headings_inside_fences() {
    let markdown = "```\n## Tasks\n```\nend\n";
    assert_eq!(insert(markdown).0, "```\n## Tasks\n```\nend\n\n- [ ] New\n");
}

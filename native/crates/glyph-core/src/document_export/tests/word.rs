use std::collections::HashSet;

use super::{part, word_body, word_files};

fn numbers(xml: &str) -> Vec<&str> {
    let after = xml.split("<w:numId w:val=\"").skip(1);
    after.map(|rest| rest.split('"').next().unwrap()).collect()
}

#[test]
fn headings_use_the_styles_word_knows() {
    let body = word_body("# One\n\n### Three\n\nText");
    assert!(body.contains("<w:pStyle w:val=\"Heading1\"/>"), "{body}");
    assert!(body.contains("<w:pStyle w:val=\"Heading3\"/>"), "{body}");
}

#[test]
fn marks_become_run_properties_in_the_order_word_wants() {
    let body =
        word_body("***~~x~~*** ==y== <span data-glyph-color=\"red\">z</span> `c` H<sub>2</sub>");
    assert!(
        body.contains("<w:rPr><w:b/><w:bCs/><w:i/><w:iCs/><w:strike/></w:rPr>"),
        "{body}"
    );
    assert!(
        body.contains("w:fill=\"FDEEAF\"/></w:rPr><w:t xml:space=\"preserve\">y"),
        "{body}"
    );
    assert!(
        body.contains("<w:color w:val=\"D44C47\"/></w:rPr><w:t xml:space=\"preserve\">z"),
        "{body}"
    );
    assert!(body.contains("<w:rStyle w:val=\"CodeText\"/>"), "{body}");
    assert!(
        body.contains("<w:vertAlign w:val=\"subscript\"/>"),
        "{body}"
    );
}

#[test]
fn every_numbered_list_starts_on_its_own() {
    let files = word_files("1. a\n2. b\n   1. c\n\ntext\n\n5. d\n6. e\n\ntext\n\n- f\n");
    let body = part(&files, "word/document.xml");
    assert_eq!(numbers(&body), ["2", "2", "3", "4", "4", "1"]);
    let numbering = part(&files, "word/numbering.xml");
    let fourth = "<w:num w:numId=\"4\"><w:abstractNumId w:val=\"1\"/>";
    let (_, fourth) = numbering.split_once(fourth).unwrap();
    assert!(fourth
        .trim_start()
        .starts_with("<w:lvlOverride w:ilvl=\"0\"><w:startOverride w:val=\"5\"/>"));
}

#[test]
fn a_second_paragraph_of_an_item_has_no_number() {
    let body = word_body("1. a\n\n   b\n\n2. c\n");
    assert_eq!(numbers(&body).len(), 2, "{body}");
    assert_eq!(body.matches("<w:ind w:left=\"720\"").count(), 3, "{body}");
}

#[test]
fn deep_lists_stay_within_the_levels_of_word() {
    let list: String = (0..14)
        .map(|depth| "  ".repeat(depth) + "- item\n")
        .collect();
    let body = word_body(&list);
    assert_eq!(numbers(&body).len(), 14);
    assert!(body.contains("<w:ilvl w:val=\"8\"/>") && !body.contains("<w:ilvl w:val=\"9\"/>"));
}

#[test]
fn tasks_are_checkboxes() {
    let body = word_body("- [x] done\n- [ ] open\n");
    assert_eq!(body.matches("<w14:checkbox>").count(), 2, "{body}");
    assert_eq!(
        body.matches("<w14:checked w14:val=\"1\"/>").count(),
        1,
        "{body}"
    );
    assert!(numbers(&body).is_empty(), "{body}");
}

#[test]
fn tables_keep_alignment_and_every_cell_has_a_paragraph() {
    let body = word_body("| a | b |\n|:-:|--:|\n| | 1 |\n");
    assert_eq!(body.matches("<w:tc>").count(), 4, "{body}");
    assert_eq!(
        body.matches("<w:jc w:val=\"center\"/>").count(),
        1,
        "{body}"
    );
    assert_eq!(body.matches("<w:jc w:val=\"right\"/>").count(), 2, "{body}");
    assert_eq!(body.matches("<w:tblHeader/>").count(), 1, "{body}");
    for cell in body.split("</w:tc>").filter(|cell| cell.contains("<w:tc>")) {
        assert!(
            cell.ends_with("</w:p>") || cell.ends_with("<w:p/>"),
            "{cell}"
        );
    }
}

#[test]
fn joined_cells_are_joined_in_word() {
    let table = "<table><tr><td rowspan=2>a</td><td colspan=2>b</td></tr><tr><td>c</td><td>d</td></tr></table>";
    let body = word_body(table);
    assert_eq!(body.matches("<w:gridCol").count(), 3, "{body}");
    assert!(body.contains("<w:gridSpan w:val=\"2\"/>"), "{body}");
    assert!(body.contains("<w:vMerge w:val=\"restart\"/>") && body.contains("<w:vMerge/>"));
}

#[test]
fn a_table_is_never_the_last_thing_in_a_cell() {
    let body = word_body("<table><tr><td><table><tr><td>in</td></tr></table></td></tr></table>");
    assert_eq!(body.matches("<w:tbl>").count(), 2, "{body}");
    assert!(!body.contains("</w:tbl></w:tc>"), "{body}");
}

#[test]
fn footnotes_are_real_footnotes() {
    let files = word_files("One[^a] and again[^a].\n\n[^a]: The **note**.\n");
    let body = part(&files, "word/document.xml");
    assert_eq!(body.matches("<w:footnoteReference w:id=\"1\"/>").count(), 1);
    assert_eq!(body.matches("NOTEREF").count(), 1);
    let notes = part(&files, "word/footnotes.xml");
    assert!(notes.contains("<w:footnote w:id=\"1\">") && notes.contains("<w:footnoteRef/>"));
    assert!(notes.contains("note</w:t>"), "{notes}");
}

#[test]
fn pictures_fit_the_page_and_are_stored_once() {
    let files = word_files("![a](x.png) ![b](x.png) ![gone](missing.png)");
    let media = files
        .iter()
        .filter(|(name, _)| name.starts_with("word/media/"));
    assert_eq!(media.count(), 1);
    let body = part(&files, "word/document.xml");
    assert_eq!(
        body.matches("<wp:extent cx=\"5486400\" cy=\"2743200\"/>")
            .count(),
        2,
        "{body}"
    );
    assert!(
        body.contains("descr=\"a\"") && body.contains("[gone]"),
        "{body}"
    );
}

#[test]
fn ids_are_unique_and_links_have_targets() {
    let note = "# A\n\n[x](#a) ![p](p.png) t[^1] [y](https://example.com) $z$\n\n# A\n\n[z](#a-1)\n\n[^1]: n [w](https://example.com/w)\n";
    let files = word_files(note);
    let body = part(&files, "word/document.xml");
    for name in ["<w:bookmarkStart w:id=\"", "<wp:docPr id=\""] {
        let ids: Vec<_> = body
            .split(name)
            .skip(1)
            .map(|rest| rest.split('"').next())
            .collect();
        assert_eq!(
            ids.iter().collect::<HashSet<_>>().len(),
            ids.len(),
            "{body}"
        );
        assert!(ids.len() >= 2, "{name}");
    }
    for anchor in body.split("w:anchor=\"").skip(1) {
        let anchor = anchor.split('"').next().unwrap();
        assert!(body.contains(&format!("w:name=\"{anchor}\"")), "{anchor}");
    }
    let links = part(&files, "word/_rels/footnotes.xml.rels");
    assert!(links.contains("https://example.com/w"), "{links}");
}

#[test]
fn right_to_left_paragraphs_are_marked() {
    let body = word_body("مرحبا English عالم\n\nplain\n");
    assert_eq!(body.matches("<w:bidi/>").count(), 1, "{body}");
    assert_eq!(body.matches("<w:rtl/>").count(), 2, "{body}");
}

#[test]
fn code_keeps_its_lines_and_tabs() {
    let body = word_body("```rust\nfn a() {\n\tb  c\n}\n```\n");
    assert_eq!(body.matches("<w:p>").count(), 1, "{body}");
    assert_eq!(body.matches("<w:br/>").count(), 2, "{body}");
    assert!(
        body.contains("<w:tab/><w:t xml:space=\"preserve\">b  c</w:t>"),
        "{body}"
    );
}

#[test]
fn an_empty_note_is_an_empty_document() {
    let files = word_files("");
    assert!(part(&files, "word/document.xml").contains("<w:body><w:sectPr>"));
    let core = part(&files, "docProps/core.xml");
    assert!(
        core.contains("<dc:title>My note</dc:title><dc:creator>Glyph</dc:creator>"),
        "{core}"
    );
}

#[test]
fn boxes_next_to_each_other_stay_apart() {
    let gaps = |markdown| word_body(markdown).matches("w:lineRule=\"exact\"").count();
    assert_eq!(gaps("```\na\n```\n\n```\nb\n```\n"), 1);
    assert_eq!(gaps("> [!note]\n> a\n\n> [!note]\n> b\n"), 1);
    assert_eq!(gaps("```\na\n```\n\ntext\n\n> b\n"), 0);
}

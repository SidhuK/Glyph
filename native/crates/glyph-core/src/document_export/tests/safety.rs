use super::{print_html, printed, word_files, ExportDocument, Pictures};

const HOSTILE: &str = r##"
<script>document.title = "x"</script>
<img src=x onerror="run()"> <iframe src="https://example.com/frame"></iframe>
[js](javascript:run()) <a href="JaVaScRiPt:run()" onclick="run()">x</a> [d](data:text/html,x)
![f](file:///etc/hosts) ![r](https://example.com/r.png) ![p](//example.com/p.png)

<style>@import url(https://example.com/a.css); p { background: url("https://example.com/b.png") }</style>

<div style="background-image: url(https://example.com/c.png); color: red">div</div>

<svg onload="run()"><script>run()</script><foreignObject><img src="https://example.com/z.png"></foreignObject><image href="https://example.com/i.png"/><circle r="3"/></svg>

```html
<object data="https://example.com/o"></object><video src="https://example.com/v.mp4"></video><link rel="stylesheet" href="https://example.com/l.css"><meta http-equiv="refresh" content="0;url=https://example.com/m"><base href="https://example.com/base"><form action="https://example.com/form"><button>b</button></form>
```

</main></body></html>
"##;

#[test]
fn a_page_holds_nothing_that_runs_or_loads() {
    let html = printed(HOSTILE);
    for bad in [
        "<script", "onerror", "onclick", "onload", "<iframe", "<object", "<video", "<link",
        "<meta", "<base", "<form", "url(", "@import", "file:", "<svg", "</main>",
    ] {
        let lower = html.to_lowercase();
        assert!(!lower.contains(bad), "{bad} in {html}");
    }
    assert!(!html.to_lowercase().contains("href=\"javascript"), "{html}");
    for source in html.split("src=\"").skip(1) {
        assert!(source.starts_with("data:image/"), "{source}");
    }
}

#[test]
fn a_page_forbids_everything_but_inlined_pictures() {
    let page = print_html(
        &ExportDocument::read("x", "a.md").unwrap(),
        &Pictures::new(),
    );
    let policy = "default-src 'none'; img-src data:; style-src 'unsafe-inline'";
    let policy = page.find(policy).unwrap();
    assert!(policy < page.find("<style>").unwrap());
}

#[test]
fn word_files_link_only_to_addresses() {
    let files = word_files(HOSTILE);
    let links = super::part(&files, "word/_rels/document.xml.rels");
    for link in links
        .split("<Relationship ")
        .filter(|link| link.contains("External"))
    {
        assert!(link.contains("Target=\"https://example.com/"), "{link}");
        assert!(link.contains("/hyperlink\""), "{link}");
    }
}

#[test]
fn every_part_of_a_word_file_is_well_formed() {
    let names = "[a\"<b>&'](https://x.test/?a=\"<&'>) ![\"/><w:evil/>](p\"<&.png) \
                 [[a|\"</w:t><w:evil/>]] <a href='https://x.test/\"><w:evil/>'>z</a>\n\n\
                 # \"</w:p>\n\n[x](#\"</w:p>)\n\n[^\"<]\n\n[^\"<]: ]]></w:t>\n\n\
                 $\"</a:t>$ <img src='p.png' alt='\"/><w:evil/>' width='1e39' height='-1'>\n\n";
    let tables = "<table><tr><td colspan='999999' rowspan='999999'>a</td><td rowspan='-1'>\
                  </td></tr><tr><table><tr></tr></table></tr></table>\n";
    for note in [HOSTILE, names, tables] {
        for (name, content) in word_files(note) {
            let is_xml = name.ends_with(".xml") || name.ends_with(".rels");
            if let Some(text) = is_xml.then(|| String::from_utf8(content).unwrap()) {
                let read = roxmltree::Document::parse(&text).map(|_| ());
                assert_eq!(read, Ok(()), "{name}: {text}");
                assert!(!text.contains("<w:evil"), "{name}: {text}");
            }
        }
    }
}

#[test]
fn letters_that_xml_forbids_are_left_out() {
    let text = "a\u{1}b\u{c}c\u{fffe}d\u{1b}[0m";
    let html = printed(text);
    assert!(html.contains("ab"), "{html}");
    for files in [html, super::word_body(text)] {
        assert!(!files.contains(['\u{1}', '\u{fffe}', '\u{1b}']), "{files}");
    }
}

#[test]
fn markers_typed_by_hand_stay_text() {
    let text = "\u{e000}0\u{e001} \u{f8ff}1\u{f8ff} [[A]]";
    assert!(printed(text).contains("<a>A</a>"));
}

#[test]
fn very_deep_notes_do_not_overflow() {
    let quotes = "> ".repeat(3000) + "deep";
    let tags = "<div>".repeat(5000) + "deep";
    let list: String = (0..300)
        .map(|depth| "  ".repeat(depth) + "- item\n")
        .collect();
    for note in [quotes, tags, list] {
        let run = move || {
            let page = printed(&note);
            super::word_body(&note).len() + page.len()
        };
        let thread = std::thread::Builder::new().stack_size(16 << 20);
        assert!(thread.spawn(run).unwrap().join().unwrap() > 0);
    }
}

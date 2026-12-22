pub const NOTES: &[(&str, &str)] = &[
    ("empty", ""),
    ("no final newline", "one\n\ntwo"),
    ("blank lines", "\n\n\none\n\n\n\ntwo\n\n\n"),
    (
        "byte order mark and CRLF",
        "\u{feff}---\r\ntitle: x\r\n---\r\n\r\n# One\r\n\r\ntwo  \r\nthree\r\n",
    ),
    ("mixed endings", "one\r\ntwo\n\nthree\r\n\r\nfour\n"),
    (
        "front matter",
        "---\n# a comment\ntitle:   'x'   # why\ntags: [ a,b ]\nnested:\n    deep: {a: 1}\n---\nbody\n",
    ),
    ("broken front matter", "---\ntitle: [\n---\nbody\n"),
    (
        "setext headings",
        "One\n===\n\nTwo\n---\n\n###   Three   ###\n",
    ),
    (
        "comments",
        "<!-- keep\n\n  me -->\n\nbefore <!-- in --> after\n\n%% hidden %%\n",
    ),
    (
        "loose and odd lists",
        "*   a\n\n    more\n*   b\n+ c\n- d\n   - e\n\t- f\n\n3) x\n3) y\n7) z\n",
    ),
    ("repeated numbers", "1. a\n1. b\n1. c\n\nx\n\n2. d\n4. e\n"),
    (
        "tasks",
        "- [ ] a\n- [x] b\n- [X] c\n- [-] d\n- [/] e\n    - [ ] f\n1. [ ] g\n- [ ]\n- [] h\n",
    ),
    (
        "tables",
        "|a|b|\n|-|:-:|\n|1|2|\n\na | b\n--|--\n1 | `x\\|y`\n3\n\n| x |\n| --- |\n",
    ),
    (
        "code",
        "~~~ js  title=x\nlet a\n~~~\n\n````md\n```\nx\n```\n````\n\n    indented\n\ttab\n\n```\nopen\n",
    ),
    (
        "links",
        "[a][1] ![b][Two] [three] <https://a.b> https://c.d\n\n[1]: http://x 'T'\n[Two]: <y z>\n  \"t\"\n",
    ),
    (
        "Glyph links",
        "[[A]] [[a/B.md#C|d]] ![[x.png|300]] ![[Note#^id]] [[]] [[ a ]]\n",
    ),
    (
        "html",
        "<div align=\"center\">\n\n**x**\n\n</div>\n\n<details open>\n<summary>S</summary>\n\nbody\n\n</details>\n\n<img src=\"a.png\" width=30>\n",
    ),
    (
        "colours",
        "<span data-glyph-color=\"red\" style=\"color: var(--glyph-inline-color-red)\">a</span> <mark class=x>b</mark> <mark>e</mark> ==c== <u>d</u>\n",
    ),
    (
        "callouts",
        "> [!NOTE]- Title\n> text\n>\n> > [!tip]\n> > inner\nlazy\n\n> plain\n",
    ),
    ("math", "$a_1$ and \\$5 $6\n\n$$\nx\n\ny\n$$\n\n$$z$$\n"),
    (
        "footnotes",
        "a[^1] b[^long note]\n\n[^1]: one\n    two\n\n    three\n[^x]: y\n",
    ),
    (
        "emphasis",
        "__a__ _b_ ***c*** *d **e*** a*b*c snake_case_word ~~f~~ ~g~ `` ` ``\n",
    ),
    (
        "escapes and entities",
        "\\* \\# 1\\. &amp; &copy; &nbsp;x\u{a0}y a\\\nb  \nc\ttab \\[x\\]\n",
    ),
    ("dividers", "a\n\n***\n\n- - -\n\n___\n\nb\n"),
    (
        "other scripts",
        "日本語 #タグ 🙂👨‍👩‍👧 e\u{301} שלום\n\n- 한국어\n",
    ),
    (
        "unknown syntax",
        ":::note\ntext\n:::\n\n{{ template }} ^block-id\n\nTerm\n: Definition\n\n[TOC]\n\n[[toc]]\n",
    ),
    (
        "tags and people",
        "#a/b #1 #x-y @someone @[Two Words] a#b #tag.\n",
    ),
    (
        "task fields",
        "- [ ] x [due:: 2026-01-02] (priority:: high) 📅 2026-01-02 #t\n",
    ),
    (
        "trailing spaces",
        "one   \ntwo \n\n   three\n \t \nfour\t\n",
    ),
    ("a space before a line break", "one \ntwo\n\n*  a \n   b\n"),
];

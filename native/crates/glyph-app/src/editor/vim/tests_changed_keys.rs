use super::{
    outcome::{Effect, Message},
    tests::{check, page},
};

const LINES: &str = "a1 a2 a3\nb\nc\nd\ne";

#[test]
fn a_mapping_runs_its_keys_where_it_is_wanted() {
    check(&[
        (LINES, ":nmap X dd<cr>2X", "‸c\nd\ne"),
        (LINES, ":omap X w<cr>dXX", "‸a2 a3\nb\nc\nd\ne"),
        (LINES, ":nmap jk dd<cr>jk", "‸a1 a2 a3\nb\nc\nd\ne"),
        (LINES, ":nmap d w<cr>d", "a1 ‸a2 a3\nb\nc\nd\ne"),
        (LINES, ":nmap a w<cr>\"addp", "b\n‸a1 a2 a3\nc\nd\ne"),
        (LINES, ":nmap w dw<cr>w", "‸a2 a3\nb\nc\nd\ne"),
        (LINES, ":nnoremap w dw<cr>w", "‸a2 a3\nb\nc\nd\ne"),
        (LINES, ":nmap X dd p<cr>X", "‸b\nc\nd\ne"),
        (LINES, ":nmap <lt>Up> x<cr>jk<up>", "‸1 a2 a3\nb\nc\nd\ne"),
        ("a\nb‸c", ":map X x<cr>vX", "a\n‸b"),
        ("ab", ":nmap X ihello<lt>Esc><cr>X", "hell‸oab"),
        ("ab", ":map X x<cr>:unmap X<cr>X", "‸ab"),
        ("ab", ":map X x<cr>:nmapclear<cr>X", "‸ab"),
        ("ab", ":map X x<cr>:nmapclear<cr>vX", "‸b"),
        ("ab", ":map :foo x<cr>:foo<cr>", "‸b"),
        (LINES, ":map :foo :d<cr>:foo<cr>", "‸b\nc\nd\ne"),
        (LINES, ":nmap X :d<lt>CR><cr>X", "‸b\nc\nd\ne"),
        ("ab", ":map :foo :foo<cr>:foo<cr>x", "‸b"),
    ]);
}

#[test]
fn a_mapping_ends_typing_and_takes_its_letters_back() {
    check(&[
        ("ab", ":imap jj <lt>Esc><cr>ofoojjx", "ab\nf‸o"),
        ("ab", ":imap jj <lt>Esc><cr>ofoojk", "ab\nfoojk‸"),
        ("ab", ":imap jj <lt>Esc><cr>onjjj", "ab\n‸n"),
        ("ab", ":imap <lt>C-t> x<cr>i<c-t>", "x‸ab"),
        ("ab", ":imap jj <lt>Esc><cr>qaAcjjq0@a", "abc‸c"),
    ]);
}

#[test]
fn refused_mappings_and_options_say_why() {
    let said = |keys: &str| match page("ab").keys(keys).effects.pop() {
        Some(Effect::Say(message)) => Some(message),
        _ => None,
    };
    let listing = |text: &str| Some(Message::Listing(text.into()));
    assert_eq!(
        said(":nmap X<cr>"),
        Some(Message::InvalidMapping("nmap X".into()))
    );
    assert_eq!(said(":unmap X<cr>"), Some(Message::NoMapping("X".into())));
    assert_eq!(
        said(":set foo<cr>"),
        Some(Message::UnknownOption("foo".into()))
    );
    assert_eq!(
        said(":set pcre=3<cr>"),
        Some(Message::InvalidOption("pcre=3".into()))
    );
    assert_eq!(said(":set nopcre<cr>:set pcre?<cr>"), listing("nopcre"));
    assert_eq!(said(":set pcre!<cr>:set pcre?<cr>"), listing("nopcre"));
    assert_eq!(said(":set tw=60<cr>:set tw?<cr>"), listing("tw=60"));
    assert_eq!(said(":set tw<cr>"), listing("tw=80"));
}

#[test]
fn options_change_what_keys_do() {
    check(&[
        (
            "aa bb cc dd ee\nff",
            ":set tw=5<cr>gqj",
            "aa bb\ncc dd\nee\n‸ff",
        ),
        ("aa bb cc", ":set tw=5<cr>gww", "‸aa bb\ncc"),
        ("a+b ab", r":set nopcre<cr>:s/a\+b/x/<cr>", "‸a+b x"),
        (
            "foo foobar",
            r":set nopcre<cr>:s/\<lt>foo\>/$1/g<cr>",
            "‸$1 foobar",
        ),
        ("ab ab", ":set langmap=xw<cr>x", "ab ‸ab"),
        ("ab xb", ":set langmap=xw<cr>fx", "ab ‸xb"),
    ]);
}

#[test]
fn a_substitution_can_ask_first() {
    let text = "a a\na b\na";
    check(&[
        (text, ":%s/a/x/c<cr>yny", "x a\na b\n‸x"),
        (text, ":%s/a/x/gc<cr>yna", "x a\nx b\n‸x"),
        (text, ":%s/a/x/gc<cr>yq", "x ‸a\na b\na"),
        (text, ":%s/a/x/gc<cr>nl", "a ‸x\na b\na"),
        (text, ":%s/a/x/gc<cr>nnnn", "a a\na b\n‸a"),
        (text, ":%s/a/x/gc<cr>z<esc>x", "‸ a\na b\na"),
        (text, ":%s/a/aa/gc<cr>yyyy", "aa aa\naa b\n‸aa"),
        ("ab ab\nb", ":%s/b/\\n/gc<cr>a", "a\n a\n\n‸\n"),
        (
            "foo\nfoo foobar\nfoo foo",
            ":g/foo/s/foo/x/gc<cr>ynyyn",
            "x\nfoo xbar\nx ‸foo",
        ),
    ]);
    let asked = page(text).keys(":%s/a/x/gc<cr>nnnn").effects;
    assert_eq!(asked, [Effect::Say(Message::Replaced(4, "a".into()))]);
    let none = page(text).keys(":%s/z/x/c<cr>").effects;
    assert_eq!(none, [Effect::Say(Message::NotFound("z".into()))]);
}

#[test]
fn code_is_indented_again_and_prose_is_left() {
    let fenced = |language: &str, code: &str| format!("```{language}\n{code}\n```");
    for (language, code, wanted) in [
        (
            "js",
            "switch(a){\ncase 1:\nfoo();\nbreak;\ndefault:\nbar()\n}\nconst x =\n1;\nfoo\n.bar()\n.baz();",
            "switch(a){\n  case 1:\n    foo();\n    break;\n  default:\n    bar()\n}\nconst x =\n  1;\nfoo\n  .bar()\n  .baz();",
        ),
        (
            "js",
            "let s = `a\n   b`;\n/* c\n   d */\nif (a)\nb();\nconst o = {\na: 1,\n   \nb: [\n1,\n],\n};\nfoo(a,\nb);\nx = a &&\nb;",
            "let s = `a\n   b`;\n/* c\n   d */\nif (a)\n  b();\nconst o = {\n  a: 1,\n\n  b: [\n    1,\n  ],\n};\nfoo(a,\n    b);\nx = a &&\n  b;",
        ),
        (
            "rust",
            "fn a<'a>() {\nlet c = '{';\nmatch x {\nA => 1,\n}\n}",
            "fn a<'a>() {\n  let c = '{';\n  match x {\n    A => 1,\n  }\n}",
        ),
        (
            "css",
            "a{\ncolor:red;\nb:url(http://x);\n}",
            "a{\n  color:red;\n  b:url(http://x);\n}",
        ),
        ("json", "{\n\"a\":[\n1\n]}", "{\n  \"a\":[\n    1\n  ]}"),
        ("py", "def a():\n   b\n  c", "def a():\n   b\n  c"),
    ] {
        let shown = page(&fenced(language, code)).keys("=G").shown();
        assert_eq!(shown, format!("‸{}", fenced(language, wanted)));
    }
    check(&[
        ("- a\n    - b‸c\n  d", "==", "- a\n    ‸- bc\n  d"),
        (
            "- a\n  ```js\n  if(x){\n  ‸b\n  }\n  ```",
            "V=",
            "- a\n  ```js\n  if(x){\n    ‸b\n  }\n  ```",
        ),
    ]);
}

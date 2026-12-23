use super::{
    command::{Mode, Prompt},
    engine::Engine,
    key::{Key, keys_of},
    outcome::{Effect, Message},
    registers::Clipboard,
    sheet::{Sheet, Spot},
};

#[derive(Default)]
struct Memory(Option<String>);

impl Clipboard for Memory {
    fn read(&mut self) -> Option<String> {
        self.0.clone()
    }

    fn write(&mut self, text: &str) {
        self.0 = Some(text.to_owned());
    }
}

pub(super) struct Page {
    lines: Vec<String>,
    cursor: Spot,
    engine: Engine,
    clipboard: Memory,
    pub(super) effects: Vec<Effect>,
}

pub(super) fn page(text: &str) -> Page {
    let at = text.find('‸').unwrap_or(0);
    let before = &text[..at];
    let line = before.matches('\n').count();
    let column = before.rsplit('\n').next().unwrap_or("").chars().count();
    let lines = text
        .replace('‸', "")
        .split('\n')
        .map(str::to_owned)
        .collect();
    Page {
        lines,
        cursor: Spot::new(line, column),
        engine: Engine::default(),
        clipboard: Memory::default(),
        effects: Vec::new(),
    }
}

impl Page {
    fn step(
        &mut self,
        run: impl FnOnce(&mut Engine, &mut Sheet, &mut Memory) -> super::outcome::Outcome,
    ) {
        let old = self.lines.clone();
        let mut sheet = Sheet::new(old.iter().map(String::as_str), self.cursor);
        let outcome = run(&mut self.engine, &mut sheet, &mut self.clipboard);
        self.cursor = sheet.cursor;
        if let Some(change) = sheet.change() {
            assert!(!change.lines.is_empty() && !change.text.is_empty());
            self.lines.splice(change.lines, change.text);
        }
        let whole: Vec<_> = (0..sheet.len()).map(|line| sheet.line(line)).collect();
        assert_eq!(whole, self.lines);
        self.effects.extend(outcome.effects);
    }

    pub(super) fn keys(mut self, keys: &str) -> Self {
        let mut keys = keys_of(keys).into_iter();
        while let Some(key) = keys.next() {
            self.step(|engine, sheet, clipboard| engine.press(key, sheet, clipboard));
            if let Some(Effect::Ask(prompt, lead)) = self.effects.last().cloned() {
                self.effects.pop();
                let typed = keys.by_ref().take_while(|key| *key != Key::Enter);
                let typed = typed.filter_map(|key| match key {
                    Key::Char(letter) => Some(letter),
                    _ => None,
                });
                let text: String = lead.chars().chain(typed).collect();
                self.answer(prompt, &text);
            }
        }
        self
    }

    fn answer(&mut self, prompt: Prompt, text: &str) {
        self.step(|engine, sheet, clipboard| engine.answer(prompt, text, sheet, clipboard));
    }

    pub(super) fn shown(&self) -> String {
        let mut lines = self.lines.clone();
        let line = &mut lines[self.cursor.line];
        let at = super::sheet::byte_at(line, self.cursor.column);
        line.insert(at, '‸');
        lines.join("\n")
    }
}

#[track_caller]
pub(super) fn check(cases: &[(&str, &str, &str)]) {
    let wrong: Vec<String> = cases
        .iter()
        .filter_map(|(text, keys, expected)| {
            let shown = page(text).keys(keys).shown();
            (shown != *expected)
                .then(|| format!("{keys:?} on {text:?}: {shown:?}, not {expected:?}"))
        })
        .collect();
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}

#[test]
fn motions_go_where_vim_goes() {
    let two = "one two-three\n  four\n\nfive";
    let place = |keys: &str| {
        let page = page(two).keys(keys);
        (page.cursor.line, page.cursor.column)
    };
    for (keys, at) in [
        ("w", (0, 4)),
        ("2w", (0, 7)),
        ("W", (0, 4)),
        ("WW", (1, 2)),
        ("e", (0, 2)),
        ("3e", (0, 7)),
        ("E", (0, 2)),
        ("EE", (0, 12)),
        ("$b", (0, 8)),
        ("$B", (0, 4)),
        ("Gge", (2, 0)),
        ("j", (1, 0)),
        ("j^", (1, 2)),
        ("$j", (1, 5)),
        ("$jj$", (2, 0)),
        ("fo", (0, 6)),
        ("tw", (0, 4)),
        ("$F-", (0, 7)),
        ("$T-", (0, 8)),
        ("ft;", (0, 8)),
        ("ft;,", (0, 4)),
        ("G", (3, 0)),
        ("2G", (1, 2)),
        ("Ggg", (0, 0)),
        ("}", (2, 0)),
        ("G{", (2, 0)),
        ("+", (1, 2)),
        ("5|", (0, 4)),
        ("g_", (0, 12)),
        ("majjj`a", (0, 0)),
        ("wmajjj'a", (0, 0)),
        ("wmajjj`a", (0, 4)),
        ("wG``", (0, 4)),
        ("50%", (1, 2)),
        ("99l", (0, 12)),
        ("/f<cr>", (1, 2)),
        ("/f<cr>n", (3, 0)),
        ("/f<cr>nn", (1, 2)),
        ("?f<cr>", (3, 0)),
        ("G<c-o>", (0, 0)),
        ("G<c-o><c-i>", (3, 0)),
    ] {
        assert_eq!(place(keys), at, "{keys:?}");
    }
}

#[test]
fn brackets_and_sentences_are_found() {
    check(&[
        ("a (b [c] d) e", "%", "a (b [c] d‸) e"),
        ("a (b [c] d‸) e", "%", "a ‸(b [c] d) e"),
        ("One. Two! Three", ")", "One. ‸Two! Three"),
        ("One. Two! ‸Three", "((", "‸One. Two! Three"),
        ("(a ‸b c)", "[(", "‸(a b c)"),
    ]);
}

#[test]
fn operators_take_motions_objects_and_counts() {
    check(&[
        ("one two three", "dw", "‸two three"),
        ("one two three", "d2w", "‸three"),
        ("one two three", "2dw", "‸three"),
        ("one ‸two\nthree", "dw", "one‸ \nthree"),
        ("one ‸two three", "de", "one ‸ three"),
        ("one two ‸three", "db", "one ‸three"),
        ("one ‸two three", "d$", "one‸ "),
        ("one ‸two three", "D", "one‸ "),
        ("one ‸two three", "d0", "‸two three"),
        ("a\n‸b\nc", "dd", "a\n‸c"),
        ("a\nb\n‸c", "dd", "a\n‸b"),
        ("only", "dd", "‸"),
        ("a\nb\nc\nd", "2dd", "‸c\nd"),
        ("a\n‸b\nc\nd", "dj", "a\n‸d"),
        ("a\nb\n‸c\nd", "dk", "a\n‸d"),
        ("a\n‸b\nc", "dG", "‸a"),
        ("a\nb\n‸c", "dgg", "‸"),
        ("one two", "xx", "‸e two"),
        ("one two", "3x", "‸ two"),
        ("one ‸two", "X", "one‸two"),
        ("say (a ‸b) c", "di(", "say (‸) c"),
        ("say (a ‸b) c", "da(", "say ‸ c"),
        ("say \"a ‸b\" c", "di\"", "say \"‸\" c"),
        ("one ‸two three", "diw", "one ‸ three"),
        ("one ‸two three", "daw", "one ‸three"),
        ("a\nb\n‸\nc\nd\n\ne", "jdip", "a\nb\n\n‸\ne"),
        ("a\nb\n\n‸c\nd\n\ne", "dap", "a\nb\n\n‸e"),
        ("<b>o‸ne</b>", "dit", "<b>‸</b>"),
        ("<p><b>o‸ne</b></p>", "dat", "<p>‸</p>"),
        ("a, b, c", "df,", "‸ b, c"),
        ("a, b, c", "dt,", "‸, b, c"),
        ("one\n‸two\n\nthree", "d}", "one\n‸\nthree"),
        ("‸one two foo", "d/foo<cr>", "‸foo"),
        ("ONE ‸Two", "guu", "one ‸two"),
        ("one ‸two", "gUiw", "one ‸TWO"),
        ("one", "~", "O‸ne"),
        ("one", "3~", "ON‸E"),
        ("one", "g?w", "‸bar"),
        ("a\nb\nc", ">j", "  ‸a\n  b\nc"),
        ("    a", "<<", "  ‸a"),
        ("a\n  b\nc", "J", "a‸ b\nc"),
        ("a\nb\nc", "3J", "a b‸ c"),
        ("a\n b", "gJ", "a‸ b"),
        ("n 007 x", "<c-a>", "n 00‸8 x"),
        ("n -1 x", "2<c-a>", "n ‸1 x"),
        ("n 3 x", "5<c-x>", "n -‸2 x"),
    ]);
}

#[test]
fn typing_ends_with_escape_and_repeats() {
    check(&[
        ("one two", "cwnew<esc>", "ne‸w two"),
        ("one  two", "cwnew<esc>w.", "new  ne‸w"),
        ("o two", "cwnew<esc>", "ne‸w two"),
        ("one", "ccnew<esc>", "ne‸w"),
        ("  one", "Snew<esc>", "  ne‸w"),
        ("one ‸two", "Cx<esc>", "one ‸x"),
        ("one", "Ax<esc>", "one‸x"),
        ("  one‸ two", "Ix<esc>", "  ‸xone two"),
        ("a\nb", "onew<esc>", "a\nne‸w\nb"),
        ("  a\nb", "onew<esc>", "  a\n  ne‸w\nb"),
        ("a\nb", "jOnew<esc>", "a\nne‸w\nb"),
        ("a", "3ix<esc>", "xx‸xa"),
        ("a", "2ox<esc>", "a\nx\n‸x"),
        ("a\nb\nc", "A;<esc>j.j.", "a;\nb;\nc‸;"),
        ("abc", "rx", "‸xbc"),
        ("abc", "2rx", "x‸xc"),
        ("abc", "9rx", "‸abc"),
        ("abcdef", "Rxy<esc>", "x‸ycdef"),
        ("one two", "sx<esc>", "‸xne two"),
        ("a b c d", "dw.", "‸c d"),
        ("a\nb\nc", "ddu", "‸b\nc"),
        ("one two", "ea big<c-w>small<esc>", "one smal‸l two"),
        ("a b", "yiwA <c-r>0<esc>", "a b ‸a"),
    ]);
}

#[test]
fn registers_hold_what_was_taken() {
    check(&[
        ("a\nb", "yyp", "a\n‸a\nb"),
        ("a\nb", "yyP", "‸a\na\nb"),
        ("a\nb", "ddp", "b\n‸a"),
        ("ab", "xp", "b‸a"),
        ("one two", "yiwwP", "one on‸etwo"),
        ("one two", "yw$p", "one twoone‸ "),
        ("a\nb\nc", "yyjdd\"0p", "a\nc\n‸a"),
        ("a\nb\nc", "\"ayyj\"ayyj\"ap", "a\nb\nc\n‸b"),
        ("a\nb", "\"ayyj\"Ayy\"ap", "a\nb\n‸a\nb"),
        ("a\nb\nc", "dddd\"2p", "c\n‸a"),
        ("a\nb", "yyj\"_dd\"\"p", "a\n‸a"),
        ("a\nb", "yy3p", "a\n‸a\na\na\nb"),
        ("one two", "yiwwviwp", "one on‸e"),
        ("one two", "yiwwviwp0P", "tw‸oone one"),
    ]);
    let page = page("one").keys("\"+yy");
    assert_eq!(page.clipboard.0.as_deref(), Some("one\n"));
}

#[test]
fn visual_modes_select_and_change() {
    check(&[
        ("one two", "ved", "‸ two"),
        ("one two", "vjd", "‸ne two"),
        ("one two\nthree", "wvjd", "one‸ "),
        ("a\nb\nc", "Vjd", "‸c"),
        ("abc\nabc\nabc", "l<c-v>jd", "a‸c\nac\nabc"),
        ("abc\nabc\nabc", "l<c-v>jIx<esc>", "a‸xbc\naxbc\nabc"),
        ("abc\nab\nabc", "l<c-v>jj$Ax<esc>", "abc‸x\nabx\nabcx"),
        ("abc\nabc", "l<c-v>jcx<esc>", "a‸xc\naxc"),
        ("one two", "viwU", "‸ONE two"),
        ("one two", "vey$p", "one twoon‸e"),
        ("one two three", "wviwo<esc>", "one ‸two three"),
        ("a\nb\nc", "Vj>", "  ‸a\n  b\nc"),
        ("a\nb\nc", "VjJ", "a‸ b\nc"),
        ("abc", "vlrx", "‸xxc"),
        ("a b c", "vey<esc>wgv<esc>", "a ‸b c"),
        ("say (a ‸b) c", "vi(y$p", "say (a b) ca ‸b"),
    ]);
    let page = page("abc\nabc").keys("<c-v>jl");
    assert_eq!(page.engine.mode, Mode::VisualBlock);
}

#[test]
fn macros_replay_keys() {
    check(&[
        ("a\nb\nc", "qqA!<esc>jq@q", "a!\nb!\n‸c"),
        ("a\nb\nc", "qqA!<esc>jq2@q", "a!\nb!\nc‸!"),
        ("a b c d", "qqdwq@q@@", "‸d"),
        ("a\nb\nc", "qqA!<esc>+q99@q", "a!\nb!\nc‸!"),
    ]);
}

#[test]
fn command_lines_change_the_page() {
    check(&[
        ("a\nb\nc", ":2<cr>", "a\n‸b\nc"),
        ("a\nb\nc", ":$<cr>", "a\nb\n‸c"),
        ("a\nb\nc", ":2,3d<cr>", "‸a"),
        ("a\nb\nc", ":%s/b/x/<cr>", "a\n‸x\nc"),
        ("aa\naa", ":s/a/x/g<cr>", "‸xx\naa"),
        ("a a\na a", ":%s/a/x/<cr>u", "x a\n‸x a"),
        ("a\nb\nab\nc", ":g/a/d<cr>", "b\n‸c"),
        ("a\nb\nab\nc", ":v/a/d<cr>", "a\n‸ab"),
        ("b\nc\na", ":sort<cr>", "‸a\nb\nc"),
        ("b2\nc10\na1", ":sort! n<cr>", "‸c10\nb2\na1"),
        ("a\nb\nc", ":m$<cr>", "b\nc\n‸a"),
        ("a\nb\nc", ":3m0<cr>", "‸c\na\nb"),
        ("a\nb\nc", ":t.<cr>", "a\n‸a\nb\nc"),
        ("a\nb\nc", ":1,2y<cr>Gp", "a\nb\nc\n‸a\nb"),
        ("a\nb", ":%norm A!<cr>", "a!\nb‸!"),
        ("a\nb\nc", "Vj:d<cr>", "‸c"),
        ("a\nb\nc", ":1,2><cr>", "  ‸a\n  b\nc"),
        ("a\nb\nc", ":1,2j<cr>", "a‸ b\nc"),
        ("a,b", ":s/,/\\n/<cr>", "a\n‸b"),
        ("a b", "*:s//x/<cr>", "‸x b"),
        ("Head head", ":s/head/x/<cr>", "‸x head"),
        ("head Head", ":s/Head/x/<cr>", "‸head x"),
        ("Head head", ":s/head/x/I<cr>", "‸Head x"),
    ]);
    let page = page("a").keys(":wq<cr>");
    assert_eq!(page.effects, [Effect::Save, Effect::Close]);
    let page = self::page("a").keys(":nope<cr>");
    let unknown = Message::Unknown("nope".to_owned());
    assert_eq!(page.effects, [Effect::Say(unknown)]);
}

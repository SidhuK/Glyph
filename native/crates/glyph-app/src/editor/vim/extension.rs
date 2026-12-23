use std::{cell::RefCell, rc::Rc};

use gpui::{ClipboardItem, Global, KeyContext};
use markraft_core::Selection;
use markraft_gpui::{CaretShape, EditorCx, Extension, InputPolicy, Update};

use super::{
    command::{Mode, Prompt},
    engine::Engine,
    key::Key,
    maps::Maps,
    options::Options,
    outcome::{Effect, Outcome},
    registers::{Clipboard, Registers},
    search::Search,
    sheet::{Sheet, Spot},
};
use crate::editor::raw::{Page, PageEdit};

pub const VIM: &str = "glyph-vim";
const ORIGIN: &str = "extension:glyph-vim";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Painted {
    pub parts: Vec<(usize, std::ops::Range<usize>)>,
    pub caret: Option<Spot>,
}

#[derive(Default)]
pub(super) struct Running {
    pub(super) engine: Engine,
    pub(super) cursor: Spot,
    pub(super) positions: Vec<usize>,
    pub(super) typing_from: Option<usize>,
    pub(super) composing: bool,
    pub(super) unheard: bool,
    pub(super) reported: Option<Mode>,
}

#[derive(Default)]
struct Kept {
    registers: Registers,
    search: Option<Search>,
    maps: Maps,
    options: Options,
}

impl Global for Kept {}

fn trade_kept(engine: &mut Engine, cx: &mut EditorCx<'_>) {
    if let Some(app) = cx.app() {
        let kept = app.default_global::<Kept>();
        std::mem::swap(&mut engine.registers, &mut kept.registers);
        std::mem::swap(&mut engine.search, &mut kept.search);
        std::mem::swap(&mut engine.maps, &mut kept.maps);
        std::mem::swap(&mut engine.options, &mut kept.options);
    }
}

#[derive(Clone, Default)]
pub struct VimState(pub(super) Rc<RefCell<Running>>);

pub struct Vim(VimState);

struct SystemClipboard<'a, 'b>(&'a mut EditorCx<'b>);

impl Clipboard for SystemClipboard<'_, '_> {
    fn read(&mut self) -> Option<String> {
        self.0.app()?.read_from_clipboard()?.text()
    }

    fn write(&mut self, text: &str) {
        if let Some(app) = self.0.app() {
            app.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        }
    }
}

impl VimState {
    pub fn extension(&self) -> Vim {
        *self.0.borrow_mut() = Running::default();
        Vim(self.clone())
    }

    pub fn mode(&self) -> Mode {
        self.0.borrow().engine.mode
    }

    pub fn recording(&self) -> Option<char> {
        self.0.borrow().engine.recording()
    }

    pub fn takes_typing(&self) -> bool {
        self.0.borrow().engine.takes_typing()
    }

    pub fn forget_keys(&self) {
        self.0.borrow_mut().engine.forget_keys();
    }

    pub fn asks(&self) -> Option<String> {
        self.0.borrow().engine.asks().map(str::to_owned)
    }

    pub fn completes(&self, key: Key, cx: &mut EditorCx<'_>) -> bool {
        let mut held = self.0.borrow_mut();
        if held.composing {
            return false;
        }
        trade_kept(&mut held.engine, cx);
        let completes = held.engine.completes(key);
        trade_kept(&mut held.engine, cx);
        completes
    }

    pub fn press(&self, key: Key, cx: &mut EditorCx<'_>) -> Vec<Effect> {
        self.step(cx, |engine, sheet, clipboard| {
            engine.press(key, sheet, clipboard)
        })
    }

    pub fn answer(&self, prompt: Prompt, text: &str, cx: &mut EditorCx<'_>) -> Vec<Effect> {
        self.step(cx, |engine, sheet, clipboard| {
            engine.answer(prompt, text, sheet, clipboard)
        })
    }

    pub fn unheard<R>(&self, run: impl FnOnce() -> R) -> R {
        self.0.borrow_mut().unheard = true;
        let answer = run();
        self.0.borrow_mut().unheard = false;
        answer
    }

    pub fn select_again(&self, cx: &mut EditorCx<'_>) {
        let page = Page::of(cx.state(), cx.projection());
        let held = self.0.borrow();
        let sheet = Sheet::new((0..page.len()).map(|line| page.line(line)), held.cursor);
        let (anchor, head) = shown_selection(&held.engine, &sheet);
        drop(sheet);
        drop(held);
        let selection = Selection::text(page.position(anchor), page.position(head));
        cx.select(selection, true);
    }

    pub fn go_to(&self, line: usize, cx: &mut EditorCx<'_>) {
        self.step(cx, |_, sheet, _| {
            let line = line.min(sheet.len() - 1);
            sheet.cursor = Spot::new(line, sheet.first_text(line));
            Outcome::default()
        });
    }

    pub fn follow_caret(&self, cx: &mut EditorCx<'_>) {
        let head = Page::of(cx.state(), cx.projection()).head;
        self.place(head, cx);
    }

    pub fn place(&self, spot: Spot, cx: &mut EditorCx<'_>) {
        self.step(cx, |_, sheet, _| {
            sheet.cursor = spot;
            Outcome::default()
        });
    }

    fn step(
        &self,
        cx: &mut EditorCx<'_>,
        run: impl FnOnce(&mut Engine, &mut Sheet, &mut dyn Clipboard) -> Outcome,
    ) -> Vec<Effect> {
        if cx.is_composing() {
            return Vec::new();
        }
        let page = Page::of(cx.state(), cx.projection());
        let mut held = self.0.borrow_mut();
        let cursor = match held.engine.mode.is_visual() {
            true => held.cursor,
            false => page.head,
        };
        let mut sheet = Sheet::new((0..page.len()).map(|line| page.line(line)), cursor);
        trade_kept(&mut held.engine, cx);
        let mut outcome = run(&mut held.engine, &mut sheet, &mut SystemClipboard(cx));
        trade_kept(&mut held.engine, cx);
        held.cursor = sheet.cursor;
        let change = sheet.change();
        let (anchor, head) = shown_selection(&held.engine, &sheet);
        drop(sheet);
        drop(held);
        if outcome.begins {
            cx.begin_undo_group();
        }
        let edit = match change {
            Some(change) => PageEdit {
                lines: change.lines,
                text: change.text,
                anchor,
                head,
            },
            None => PageEdit {
                lines: 0..0,
                text: Vec::new(),
                anchor,
                head,
            },
        };
        let changes = !edit.lines.is_empty();
        let moves = changes || anchor != page.anchor || head != page.head;
        if moves && let Some(spec) = edit.spec(cx.state(), &page) {
            cx.dispatch([spec]);
        }
        if outcome.ends {
            cx.end_undo_group();
        }
        for effect in &outcome.effects {
            self.change_history(effect, cx);
        }
        self.remember(cx);
        self.report(cx);
        cx.notify();
        outcome
            .effects
            .retain(|effect| !matches!(effect, Effect::Undo(_) | Effect::Redo(_)));
        outcome.effects
    }

    fn report(&self, cx: &mut EditorCx<'_>) {
        let mut held = self.0.borrow_mut();
        let mode = held.engine.mode;
        if held.reported.replace(mode) != Some(mode) {
            cx.emit(Rc::new(mode));
        }
    }

    pub fn painted(&self) -> Painted {
        let held = self.0.borrow();
        let mode = held.engine.mode;
        let caret = mode.is_visual().then_some(held.cursor);
        let mut parts = Vec::new();
        if mode == Mode::VisualBlock {
            let (one, other) = (held.engine.anchor, held.cursor);
            let left = one.column.min(other.column);
            let right = match held.engine.to_line_end() {
                true => usize::MAX,
                false => one.column.max(other.column) + 1,
            };
            let lines = one.line.min(other.line)..=one.line.max(other.line);
            parts.extend(lines.map(|line| (line, left..right)));
        }
        Painted { parts, caret }
    }
}

fn shown_selection(engine: &Engine, sheet: &Sheet) -> (Spot, Spot) {
    let (anchor, cursor) = (sheet.inside(engine.anchor), sheet.cursor);
    let past = |spot: Spot| Spot::new(spot.line, sheet.next_column(spot));
    if let Some(found) = engine.selected_hit(sheet) {
        return found;
    }
    match engine.mode {
        Mode::Visual if cursor >= anchor => (anchor, past(cursor)),
        Mode::Visual => (past(anchor), cursor),
        Mode::VisualLine => {
            let start = |spot: Spot| Spot::new(spot.line, 0);
            let end = |spot: Spot| Spot::new(spot.line, sheet.width(spot.line));
            match cursor >= anchor {
                true => (start(anchor), end(cursor)),
                false => (end(anchor), start(cursor)),
            }
        }
        _ => (cursor, cursor),
    }
}

impl Extension for Vim {
    fn id(&self) -> &'static str {
        VIM
    }

    fn key_context(&self, context: &mut KeyContext) {
        let held = self.0.0.borrow();
        let mode = held.engine.mode;
        context.set("vim_mode", mode.context());
        if !held.engine.takes_typing() {
            context.add("modal");
        }
        if !held.engine.is_idle() {
            context.add("vim_pending");
        }
        if held.composing {
            context.add("vim_composing");
        }
    }

    fn input_policy(&self) -> Option<InputPolicy> {
        Some(match self.0.takes_typing() {
            true => InputPolicy::Accept,
            false => InputPolicy::Refuse,
        })
    }

    fn caret(&self) -> Option<CaretShape> {
        Some(match self.0.mode() {
            Mode::Insert => CaretShape::Bar,
            Mode::Replace => CaretShape::Underline,
            _ => CaretShape::Block,
        })
    }

    fn update(&mut self, update: &Update, cx: &mut EditorCx<'_>) {
        let state = &self.0;
        state.0.borrow_mut().composing = update.composing;
        let unheard = state.0.borrow().unheard;
        if unheard || update.composing || update.origin() == Some(ORIGIN) {
            return;
        }
        if update.replaced {
            *state.0.borrow_mut() = Running::default();
            return state.report(cx);
        }
        if update.changed() {
            for transaction in &update.transactions {
                state.follow(transaction);
            }
            state.restore(cx);
            let grown = update.is_user_event("input.type") || update.committed;
            if state.mode() == Mode::Replace && grown && update.origin().is_none() {
                state.overtype(cx);
            }
        }
        if update.selection_moved || update.changed() {
            state.after_pointer(cx);
        }
        state.report(cx);
    }
}

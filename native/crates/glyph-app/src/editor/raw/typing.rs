use gpui::{App, KeyBinding, KeyContext, NoAction, actions};
use markraft_core::{Transaction, TransactionSpec, commands::insert_text, kind::chains};
use markraft_gpui::{ActionHandler, EditorCx, Extension, Update};

use crate::editor::text::raw_lines;

use super::{
    edits::{closer, closes_after, delete_markup, indent, next_cell, set_task, wrap},
    lists::continue_markup,
    marks::RawLine,
    page::{Page, PageEdit, Spot, split_at},
    scan::Scan,
};

const RAW: &str = "raw-markdown";
const CLOSING: &str = "input.type.close";
const CONTEXT: &str = "raw_markdown";
const KEYS: Option<&str> = Some("Markraft && raw_markdown && !modal && !suggesting");
const ANY_MODE: Option<&str> = Some("Markraft && raw_markdown");

actions!(
    glyph_raw,
    [
        RawEnter,
        RawBackspace,
        RawTab,
        RawBackTab,
        RawToggleTask,
        RawMath,
        RawBold,
        RawItalic,
        RawStrike
    ]
);

pub fn init(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("enter", RawEnter, KEYS),
        KeyBinding::new("backspace", RawBackspace, KEYS),
        KeyBinding::new("tab", RawTab, KEYS),
        KeyBinding::new("shift-tab", RawBackTab, KEYS),
        KeyBinding::new("cmd-enter", RawToggleTask, ANY_MODE),
        KeyBinding::new("cmd-shift-m", RawMath, ANY_MODE),
        KeyBinding::new("cmd-b", RawBold, ANY_MODE),
        KeyBinding::new("cmd-i", RawItalic, ANY_MODE),
        KeyBinding::new("cmd-shift-b", NoAction {}, ANY_MODE),
        KeyBinding::new("cmd-shift-x", RawStrike, ANY_MODE),
    ]);
}

#[derive(Default)]
pub struct RawTyping {
    closed: Vec<usize>,
}

fn change(cx: &mut EditorCx<'_>, edit: impl FnOnce(&Page) -> Option<PageEdit>) -> bool {
    let spec = {
        let page = Page::of(cx.state(), cx.projection());
        edit(&page).and_then(|edit| edit.spec(cx.state(), &page))
    };
    spec.is_some_and(|spec| cx.dispatch([spec]).is_some())
}

fn in_table(cx: &EditorCx<'_>) -> bool {
    let projection = cx.projection();
    let line = projection.line_at(cx.head()).unwrap_or(0);
    let scan = Scan::of(projection.plain_text());
    matches!(scan.lines.get(line), Some(RawLine::Row { .. }))
}

fn split_line(page: &Page) -> Option<PageEdit> {
    let (from, to) = page.selected();
    let (before, _) = split_at(page.line(from.line), from.column);
    let (_, after) = split_at(page.line(to.line), to.column);
    let inside = before.len() - before.trim_start().len();
    let lead = &before[..inside];
    let caret = Spot::new(from.line + 1, lead.chars().count());
    Some(PageEdit {
        lines: from.line..to.line + 1,
        text: vec![before.to_owned(), [lead, after].concat()],
        anchor: caret,
        head: caret,
    })
}

impl RawTyping {
    fn typed(cx: &EditorCx<'_>, transactions: &[Transaction]) -> Option<(char, usize)> {
        let [transaction] = transactions else {
            return None;
        };
        if !transaction.is_user_event("input.type") || !cx.selection().is_cursor() {
            return None;
        }
        let head = cx.head();
        let grown = transaction.new_doc().node_size();
        (grown == transaction.start_state().doc().node_size() + 1).then_some(())?;
        let page = Page::of(cx.state(), cx.projection());
        let (before, _) = split_at(page.line(page.head.line), page.head.column);
        Some((before.chars().last()?, head))
    }

    fn pair_up(&mut self, letter: char, head: usize, cx: &mut EditorCx<'_>) {
        let page = Page::of(cx.state(), cx.projection());
        let (before, after) = split_at(page.line(page.head.line), page.head.column);
        let typed_over = after.starts_with(letter) && self.closed.contains(&head);
        if typed_over {
            let spec = TransactionSpec::new()
                .changes([markraft_core::Change::delete(head, head + 1)])
                .user_event("input.type");
            self.closed.retain(|at| *at != head);
            cx.dispatch([spec]);
            return;
        }
        let previous = &before[..before.len() - letter.len_utf8()];
        let Some(close) = closer(letter).filter(|_| closes_after(letter, previous, after)) else {
            return;
        };
        if let Some(spec) = insert_text(&close.to_string())(cx.state()) {
            let caret = markraft_core::Selection::cursor(head);
            cx.dispatch([spec.selection(caret).replace_user_event(CLOSING)]);
        }
    }
}

impl Extension for RawTyping {
    fn id(&self) -> &'static str {
        RAW
    }

    fn key_context(&self, context: &mut KeyContext) {
        context.add(CONTEXT);
    }

    fn update(&mut self, update: &Update, cx: &mut EditorCx<'_>) {
        if update.changed() {
            for transaction in &update.transactions {
                let changes = transaction.changes();
                let moved = self.closed.iter();
                let moved = moved
                    .filter_map(|at| changes.map_pos(*at, 1, markraft_core::TrackMode::Around));
                self.closed = moved.collect();
                if transaction.is_user_event(CLOSING) {
                    let caret = transaction.new_selection().head(transaction.new_doc());
                    self.closed.push(caret);
                }
            }
        }
        if update.origin().is_some() || update.composing {
            return;
        }
        if let Some((letter, head)) = Self::typed(cx, &update.transactions) {
            self.pair_up(letter, head, cx);
        } else if update.selection_moved && !update.changed() {
            self.closed.clear();
        }
    }

    fn actions(&self) -> Vec<ActionHandler> {
        vec![
            ActionHandler::new(RawEnter, |cx| {
                if !change(cx, continue_markup) {
                    change(cx, split_line);
                }
            }),
            ActionHandler::new(RawBackspace, |cx| {
                if !change(cx, delete_markup) {
                    cx.run(&chains::backspace(raw_lines::types()));
                }
            }),
            ActionHandler::new(RawTab, |cx| {
                let table = in_table(cx);
                change(cx, |page| {
                    if table {
                        next_cell(page, true)
                    } else {
                        indent(page, true)
                    }
                });
            }),
            ActionHandler::new(RawBackTab, |cx| {
                let table = in_table(cx);
                change(cx, |page| {
                    let back = table.then(|| next_cell(page, false)).flatten();
                    back.or_else(|| indent(page, false))
                });
            }),
            ActionHandler::new(RawToggleTask, |cx| {
                change(cx, |page| set_task(page, page.head.line));
            }),
            ActionHandler::new(RawMath, |cx| {
                change(cx, |page| wrap(page, "$"));
            }),
            ActionHandler::new(RawBold, |cx| {
                change(cx, |page| wrap(page, "**"));
            }),
            ActionHandler::new(RawItalic, |cx| {
                change(cx, |page| wrap(page, "*"));
            }),
            ActionHandler::new(RawStrike, |cx| {
                change(cx, |page| wrap(page, "~~"));
            }),
        ]
    }
}

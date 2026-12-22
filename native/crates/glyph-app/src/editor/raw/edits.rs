use std::sync::LazyLock;

use regex::Regex;

use super::{
    page::{Page, PageEdit, Spot, split_at},
    scan::pipes,
};

const INDENT: &str = "  ";

static TASK: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(\s*(?:>\s*)*(?:[-+*]|\d+[.)])\s+\[)([^\]])\](?:\s|$)")
        .expect("valid raw task pattern")
});
static MARKUP: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^((?:\s*>)*\s*)(?:([-+*])|(\d{1,9})([.)]))(\s+)(\[[^\]]\]\s+)?|^((?:\s*>)+\s?)")
        .expect("valid raw markup pattern")
});

fn count(text: &str) -> usize {
    text.chars().count()
}

fn ordered(page: &Page) -> (Spot, Spot) {
    page.selected()
}

pub fn wrap(page: &Page, mark: &str) -> Option<PageEdit> {
    let (from, to) = ordered(page);
    let width = count(mark);
    let mut text: Vec<String> = (from.line..=to.line)
        .map(|line| page.line(line).to_owned())
        .collect();
    let last = text.len() - 1;
    let (before, after) = split_at(&text[last], to.column);
    text[last] = [before, mark, after].concat();
    let (before, after) = split_at(&text[0], from.column);
    text[0] = [before, mark, after].concat();
    let shift = |spot: Spot| {
        Spot::new(
            spot.line,
            spot.column + if spot.line == from.line { width } else { 0 },
        )
    };
    Some(PageEdit {
        lines: from.line..to.line + 1,
        text,
        anchor: shift(page.anchor),
        head: shift(page.head),
    })
}

pub fn set_task(page: &Page, line: usize) -> Option<PageEdit> {
    let source = page.line(line);
    let found = TASK.captures(source)?;
    let status = found.get(2)?;
    let next = if status.as_str().eq_ignore_ascii_case("x") {
        " "
    } else {
        "x"
    };
    let text = [&source[..status.start()], next, &source[status.end()..]].concat();
    Some(PageEdit {
        lines: line..line + 1,
        text: vec![text],
        anchor: page.anchor,
        head: page.head,
    })
}

fn cell_starts(row: &str) -> Vec<usize> {
    let after = |byte: usize| byte + usize::from(row[byte..].starts_with(' '));
    let first = after(usize::from(row.starts_with('|')));
    let rest = pipes(row)
        .into_iter()
        .filter(|at| *at >= first)
        .map(|at| after(at + 1))
        .filter(|at| *at < row.len());
    std::iter::once(first)
        .chain(rest)
        .map(|byte| count(&row[..byte]))
        .collect()
}

pub fn next_cell(page: &Page, forward: bool) -> Option<PageEdit> {
    let caret = page.head;
    let row = page.line(caret.line);
    let starts = cell_starts(row);
    let near = if forward {
        starts.iter().find(|start| **start > caret.column)
    } else {
        starts.iter().rev().find(|start| **start < caret.column)
    };
    if let Some(column) = near {
        return Some(page.move_to(Spot::new(caret.line, *column)));
    }
    let next = if forward {
        Some(caret.line + 1).filter(|line| *line < page.len())
    } else {
        caret.line.checked_sub(1)
    };
    if let Some(line) = next.filter(|line| page.line(*line).contains('|')) {
        let starts = cell_starts(page.line(line));
        let column = if forward {
            starts.first()
        } else {
            starts.last()
        };
        return column.map(|column| page.move_to(Spot::new(line, *column)));
    }
    forward.then(|| {
        let empty = format!("| {} |", vec![""; starts.len()].join(" | "));
        let caret = Spot::new(caret.line + 1, 2);
        page.rewrite(caret.line - 1, vec![row.to_owned(), empty], caret)
    })
}

pub fn indent(page: &Page, deeper: bool) -> Option<PageEdit> {
    let (from, mut to) = ordered(page);
    if to.line > from.line && to.column == 0 {
        to.line -= 1;
    }
    let shift = |line: &str| {
        if deeper {
            return if line.is_empty() && from.line != to.line {
                0
            } else {
                INDENT.len() as isize
            };
        }
        if line.starts_with('\t') {
            return -1;
        }
        -(line
            .chars()
            .take(INDENT.len())
            .take_while(|c| *c == ' ')
            .count() as isize)
    };
    let mut text = Vec::new();
    for index in from.line..=to.line {
        let line = page.line(index);
        text.push(match shift(line) {
            0 => line.to_owned(),
            add if add > 0 => [INDENT, line].concat(),
            cut => line[cut.unsigned_abs()..].to_owned(),
        });
    }
    let moved = |spot: Spot| {
        if spot.line > to.line {
            return spot;
        }
        let by = shift(page.line(spot.line));
        Spot::new(spot.line, spot.column.saturating_add_signed(by))
    };
    Some(PageEdit {
        lines: from.line..to.line + 1,
        text,
        anchor: moved(page.anchor),
        head: moved(page.head),
    })
}

pub fn continue_markup(page: &Page) -> Option<PageEdit> {
    if !page.is_caret() {
        return None;
    }
    let caret = page.head;
    let line = page.line(caret.line);
    let found = MARKUP.captures(line)?;
    let marker = found.get(0)?.as_str();
    if caret.column < count(marker) {
        return None;
    }
    if line[marker.len()..].trim().is_empty() {
        let kept = found.get(1).map_or("", |lead| lead.as_str());
        let kept = if kept.trim().is_empty() { "" } else { kept };
        let caret = Spot::new(caret.line, count(kept));
        return Some(page.rewrite(caret.line, vec![kept.to_owned()], caret));
    }
    let (before, after) = split_at(line, caret.column);
    let part = |index: usize| found.get(index).map_or("", |part| part.as_str());
    let next = match found.get(3) {
        Some(number) => {
            let number = number.as_str().parse::<u64>().unwrap_or(0) + 1;
            [part(1), &number.to_string(), part(4), part(5)].concat()
        }
        None if found.get(2).is_some() => [part(1), part(2), part(5)].concat(),
        None => part(7).to_owned(),
    };
    let task = if found.get(6).is_some() { "[ ] " } else { "" };
    let next = [&next, task].concat();
    let spot = Spot::new(caret.line + 1, count(&next));
    let text = vec![
        before.trim_end_matches(' ').to_owned(),
        [&next, after.trim_start_matches(' ')].concat(),
    ];
    Some(page.rewrite(caret.line, text, spot))
}

pub fn delete_markup(page: &Page) -> Option<PageEdit> {
    if !page.is_caret() || page.head.column == 0 {
        return None;
    }
    let caret = page.head;
    let line = page.line(caret.line);
    let (before, after) = split_at(line, caret.column);
    if let (Some(open), Some(close)) = (before.chars().last(), after.chars().next())
        && closer(open) == Some(close)
    {
        let kept = before.len() - open.len_utf8();
        let text = [&before[..kept], &after[close.len_utf8()..]].concat();
        let caret = Spot::new(caret.line, caret.column - 1);
        return Some(page.rewrite(caret.line, vec![text], caret));
    }
    let marker = MARKUP.captures(line)?;
    if marker.get(0)?.as_str() != before {
        return None;
    }
    let kept = marker.get(1).map_or("", |lead| lead.as_str());
    let spot = Spot::new(caret.line, count(kept));
    Some(page.rewrite(caret.line, vec![[kept, after].concat()], spot))
}

pub fn closer(open: char) -> Option<char> {
    Some(match open {
        '(' => ')',
        '[' => ']',
        '{' => '}',
        '"' => '"',
        '\'' => '\'',
        '`' => '`',
        _ => return None,
    })
}

pub fn closes_after(open: char, before: &str, after: &str) -> bool {
    const CLOSED_BEFORE: &str = ")]}:;>";
    let next = after.chars().next();
    let free = next.is_none_or(|next| next.is_whitespace() || CLOSED_BEFORE.contains(next));
    if closer(open) != Some(open) {
        return free;
    }
    let previous = before.chars().last();
    free && previous.is_none_or(|letter| !letter.is_alphanumeric() && letter != open)
}

#[cfg(test)]
mod tests {
    use markraft_core::{EditorState, EditorStateConfig, Selection, projection::Projection};

    use super::*;
    use crate::editor::text::raw_lines;

    fn state(marked: &str) -> EditorState {
        let at: Vec<usize> = marked
            .char_indices()
            .filter(|(_, letter)| *letter == '@')
            .map(|(at, _)| at)
            .collect();
        let text = marked.replace('@', "");
        let doc = raw_lines::document(&text);
        let position = |byte: usize, seen: usize| {
            let before = marked[..byte].replace('@', "");
            let lines = before.matches('\n').count();
            before.chars().count() + lines + 1 + seen * 0
        };
        let anchor = position(at[0], 0);
        let head = position(*at.last().unwrap(), 0);
        let schema = raw_lines::schema().clone();
        EditorState::create(
            EditorStateConfig::new(schema)
                .doc(doc)
                .selection(Selection::text(anchor, head)),
        )
        .unwrap()
    }

    fn after(marked: &str, edit: impl Fn(&Page) -> Option<PageEdit>) -> String {
        let state = state(marked);
        let projection = Projection::of(state.doc(), state.schema());
        let page = Page::of(&state, projection.into());
        let Some(edit) = edit(&page) else {
            return "none".into();
        };
        let spec = edit.spec(&state, &page).unwrap();
        let state = state.update([spec]).unwrap().state().clone();
        let projection = Projection::of(state.doc(), state.schema());
        let page = Page::of(&state, projection.into());
        let mut lines: Vec<String> = (0..page.len()).map(|line| page.line(line).into()).collect();
        let (from, to) = page.selected();
        let mut mark = |spot: Spot| {
            let (before, after) = split_at(&lines[spot.line], spot.column);
            lines[spot.line] = [before, "@", after].concat();
        };
        mark(to);
        if from != to {
            mark(from);
        }
        lines.join("\n")
    }

    #[test]
    fn marks_go_around_the_selection() {
        assert_eq!(after("a @b@ c", |page| wrap(page, "**")), "a **@b@** c");
        assert_eq!(after("a@", |page| wrap(page, "*")), "a*@*");
        assert_eq!(after("a@b\nc@d", |page| wrap(page, "$")), "a$@b\nc@$d");
    }

    #[test]
    fn enter_continues_and_ends_lists() {
        assert_eq!(after("- a@", continue_markup), "- a\n- @");
        assert_eq!(after("9. a@b", continue_markup), "9. a\n10. @b");
        assert_eq!(after("  - [x] a@", continue_markup), "  - [x] a\n  - [ ] @");
        assert_eq!(after("> a@", continue_markup), "> a\n> @");
        assert_eq!(after("a\n- @", continue_markup), "a\n@");
        assert_eq!(after("plain@", continue_markup), "none");
        assert_eq!(after("-@ a", continue_markup), "none");
    }

    #[test]
    fn backspace_takes_a_marker_or_an_empty_pair() {
        assert_eq!(after("- @a", delete_markup), "@a");
        assert_eq!(after("(@)", delete_markup), "@");
        assert_eq!(after("- a@", delete_markup), "none");
    }

    #[test]
    fn tab_walks_the_cells_and_adds_a_row() {
        let forward = |page: &Page| next_cell(page, true);
        assert_eq!(after("| a@ | b |", forward), "| a | @b |");
        assert_eq!(
            after("| a | b@ |\n| c | d |", forward),
            "| a | b |\n| @c | d |"
        );
        assert_eq!(after("| a | b@ |", forward), "| a | b |\n| @ |  |");
        let back = |page: &Page| next_cell(page, false);
        assert_eq!(
            after("| a | b |\n| @c | d |", back),
            "| a | @b |\n| c | d |"
        );
    }

    #[test]
    fn tab_indents_the_selected_lines() {
        assert_eq!(after("a@\nb", |page| indent(page, true)), "  a@\nb");
        assert_eq!(after("@a\nb@", |page| indent(page, true)), "  @a\n  b@");
        assert_eq!(after("  a@\nb", |page| indent(page, false)), "a@\nb");
    }

    #[test]
    fn a_task_turns_over() {
        assert_eq!(after("> - [ ] a@", |page| set_task(page, 0)), "> - [x] a@");
        assert_eq!(after("- [X] a@", |page| set_task(page, 0)), "- [ ] a@");
        assert_eq!(after("- a@", |page| set_task(page, 0)), "none");
    }
}

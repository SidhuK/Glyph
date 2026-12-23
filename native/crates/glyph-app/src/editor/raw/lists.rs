use std::{collections::BTreeMap, sync::LazyLock};

use regex::Regex;

use super::page::{Page, PageEdit, Spot, split_at};

static QUOTE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\s*>)+\s?").expect("valid raw quote pattern"));
static LEAD: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(?:\s*>)*\s*").expect("valid raw lead pattern"));
static ITEM: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:([-+*])|(\d{1,9})([.)]))(\s+)(\[[^\]]\]\s+)?").expect("valid raw item pattern")
});

type Changed = BTreeMap<usize, String>;

#[derive(Clone, Debug)]
struct Item {
    lead: String,
    sign: String,
    number: Option<u64>,
    gap: String,
    is_task: bool,
    start: usize,
    end: usize,
}

impl Item {
    fn next(&self) -> String {
        let task = if self.is_task { "[ ] " } else { "" };
        [&self.lead, &self.numbered(1), &self.gap, task].concat()
    }

    fn numbered(&self, by: i64) -> String {
        self.number.map_or(self.sign.clone(), |number| {
            format!("{}{}", number.saturating_add_signed(by), self.sign)
        })
    }

    fn is_sibling(&self, other: &Self) -> bool {
        self.lead == other.lead
            && self.sign == other.sign
            && self.number.is_some() == other.number.is_some()
    }
}

fn count(text: &str) -> usize {
    text.chars().count()
}

fn is_divider(text: &str) -> bool {
    let mut marks = text.chars().filter(|letter| !letter.is_whitespace());
    let first = marks.next().filter(|mark| matches!(mark, '-' | '*'));
    first.is_some_and(|first| marks.clone().count() > 1 && marks.all(|mark| mark == first))
}

fn items(line: &str) -> Vec<Item> {
    let mut lead = LEAD.find(line).map_or("", |lead| lead.as_str()).to_owned();
    let mut at = lead.len();
    let mut found = Vec::new();
    while let Some(parts) = ITEM
        .captures(&line[at..])
        .filter(|_| !is_divider(&line[at..]))
    {
        let part = |index: usize| parts.get(index).map_or("", |part| part.as_str());
        let item = Item {
            lead: lead.clone(),
            sign: [part(1), part(3)].concat(),
            number: part(2).parse().ok(),
            gap: part(4).to_owned(),
            is_task: parts.get(5).is_some(),
            start: at,
            end: at + part(0).len(),
        };
        lead.push_str(&" ".repeat(count(part(0))));
        at = item.end;
        let is_last = item.is_task;
        found.push(item);
        if is_last {
            break;
        }
    }
    found
}

fn holder(page: &Page, line: usize, item: &Item) -> Option<Item> {
    for above in (0..line).rev() {
        let text = page.line(above);
        let lead = LEAD.find(text).map_or(0, |lead| lead.end());
        if lead == text.len() {
            continue;
        }
        let outer = |other: &Item| count(&other.lead) < count(&item.lead);
        if let Some(outer) = items(text).into_iter().rev().find(outer) {
            return Some(outer);
        }
        if lead == 0 {
            return None;
        }
    }
    None
}

fn renumber(page: &Page, changed: &mut Changed, line: usize, item: &Item, by: i64) {
    let Some(mut number) = item.number else {
        return;
    };
    for below in line + 1..page.len() {
        let text = changed.get(&below).map_or(page.line(below), String::as_str);
        let lead = LEAD.find(text).map_or("", |lead| lead.as_str());
        if lead.len() == text.len() {
            continue;
        }
        let sibling = items(text).into_iter().find(|other| item.is_sibling(other));
        let Some(sibling) = sibling else {
            if count(lead) > count(&item.lead) {
                continue;
            }
            return;
        };
        if sibling.number != Some(number + 1) {
            return;
        }
        number += 1;
        let written = &text[sibling.start..];
        let digits = written.len()
            - written
                .trim_start_matches(|c: char| c.is_ascii_digit())
                .len();
        let after = sibling.start + digits + sibling.sign.len();
        let next = [
            &text[..sibling.start],
            &sibling.numbered(by),
            &text[after..],
        ]
        .concat();
        changed.insert(below, next);
    }
}

fn edit(page: &Page, line: usize, mut text: Vec<String>, changed: Changed) -> PageEdit {
    let last = changed.keys().last().copied().unwrap_or(line);
    let below = |at: usize| changed.get(&at).cloned();
    text.extend((line + 1..=last).map(|at| below(at).unwrap_or_else(|| page.line(at).to_owned())));
    PageEdit {
        lines: line..last + 1,
        text,
        anchor: page.anchor,
        head: page.head,
    }
}

fn leave(page: &Page, line: usize, items: &[Item]) -> Option<PageEdit> {
    let (item, outer) = items.split_last()?;
    let mut changed = Changed::new();
    renumber(page, &mut changed, line, item, -1);
    let kept = if outer.is_empty() {
        match holder(page, line, item) {
            Some(holder) => {
                renumber(page, &mut changed, line, &holder, 1);
                holder.next()
            }
            None if item.lead.trim().is_empty() => String::new(),
            None => item.lead.clone(),
        }
    } else {
        page.line(line)[..item.start].to_owned()
    };
    let caret = Spot::new(line, count(&kept));
    let edit = edit(page, line, vec![kept], changed);
    Some(PageEdit {
        anchor: caret,
        head: caret,
        ..edit
    })
}

pub fn continue_markup(page: &Page) -> Option<PageEdit> {
    if !page.is_caret() {
        return None;
    }
    let caret = page.head;
    let line = page.line(caret.line);
    let items = items(line);
    let (end, next) = match items.last() {
        Some(item) => (item.end, item.next()),
        None if is_divider(line) => return None,
        None => {
            let quote = QUOTE.find(line)?.as_str();
            (quote.len(), quote.to_owned())
        }
    };
    if caret.column < count(&line[..end]) {
        return None;
    }
    if line[end..].trim().is_empty() {
        return leave(page, caret.line, &items).or_else(|| {
            Some(page.rewrite(caret.line, vec![String::new()], Spot::new(caret.line, 0)))
        });
    }
    let (before, after) = split_at(line, caret.column);
    let mut changed = Changed::new();
    if let Some(item) = items.last() {
        renumber(page, &mut changed, caret.line, item, 1);
    }
    let spot = Spot::new(caret.line + 1, count(&next));
    let text = vec![
        before.trim_end_matches(' ').to_owned(),
        [&next, after.trim_start_matches(' ')].concat(),
    ];
    Some(PageEdit {
        anchor: spot,
        head: spot,
        ..edit(page, caret.line, text, changed)
    })
}

#[cfg(test)]
mod tests {
    use super::{super::edits::tests::after, continue_markup};

    #[track_caller]
    fn check(before: &str, expected: &str) {
        assert_eq!(after(before, continue_markup), expected, "{before:?}");
    }

    #[test]
    fn enter_continues_a_list_or_a_quote() {
        check("- a@", "- a\n- @");
        check("9. a@b", "9. a\n10. @b");
        check("  - [x] a@", "  - [x] a\n  - [ ] @");
        check("> a@", "> a\n> @");
        check("- 1. a@", "- 1. a\n  2. @");
        check("- - [ ] a@", "- - [ ] a\n  - [ ] @");
        for plain in ["plain@", "-@ a", "- - -@", "* * *@"] {
            check(plain, "none");
        }
    }

    #[test]
    fn enter_in_an_empty_item_goes_out_one_level() {
        check("a\n- @", "a\n@");
        check("> - @", "> @");
        check("> @", "@");
        check("- a\n  - b\n  - @", "- a\n  - b\n- @");
        check("- [x] a\n  - b\n\n  - @", "- [x] a\n  - b\n\n- [ ] @");
        check("1. a\n   - @\n2. b", "1. a\n2. @\n3. b");
        check("- 1. a\n  2. @", "- 1. a\n- @");
        check("- 1. @", "- @");
        check("# a\n    - @", "# a\n@");
    }

    #[test]
    fn numbers_below_follow_a_new_or_a_dropped_item() {
        check(
            "1. a@\n2. b\n   - c\n\n3. d\n5. e",
            "1. a\n2. @\n3. b\n   - c\n\n4. d\n5. e",
        );
        check("1. a\n2. @\n3. b\n4. c", "1. a\n@\n2. b\n3. c");
        check("1. a@\ntext\n2. b", "1. a\n2. @\ntext\n2. b");
        check("1. a@\n1. b\n1. c", "1. a\n2. @\n1. b\n1. c");
    }
}

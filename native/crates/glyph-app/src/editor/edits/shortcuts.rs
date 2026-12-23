use markraft_commonmark::schema as md;
use markraft_core::{
    Attrs, Change, Extension, Slice, Token, TransactionSpec,
    commands::{InputRule, InputRuleMatch, input_rules, structure::markup_of},
};

const TASK_MARKERS: [&str; 5] = ["[] ", "[ ] ", "[x] ", "[X] ", "[/] "];

fn opens_task(before: &str) -> Option<usize> {
    TASK_MARKERS.contains(&before).then_some(before.len())
}

fn task_from_paragraph(found: &InputRuleMatch<'_>) -> Option<TransactionSpec> {
    let schema = found.schema;
    let place = found.doc.resolve(found.block_start).ok()?;
    let is_plain = Some(found.block.type_id()) == schema.node_id(md::PARAGRAPH);
    let inside = place.node(place.depth().checked_sub(1)?).type_id();
    let items = [md::LIST_ITEM, md::TASK_ITEM, md::TABLE_CELL];
    if !is_plain
        || items
            .iter()
            .any(|name| schema.node_id(name) == Some(inside))
    {
        return None;
    }
    let status = match found.text.trim_matches(['[', ']', ' ']) {
        "" => " ",
        "X" => "x",
        mark => mark,
    };
    let attrs = Attrs::empty()
        .with("checked", status == "x")
        .with(md::TASK_STATUS_ATTR, status);
    let wraps = [
        markup_of(schema, schema.node_id(md::BULLET_LIST)?, &Attrs::empty()),
        markup_of(schema, schema.node_id(md::TASK_ITEM)?, &attrs),
    ];
    let opens: Vec<Token> = wraps.iter().cloned().map(Token::Open).collect();
    let closes: Vec<Token> = wraps.iter().rev().cloned().map(Token::Close).collect();
    let after = found.block_start + found.block.content_size() + 1;
    Some(TransactionSpec::new().changes(vec![
        Change::insert(found.block_start - 1, Slice::from_tokens(&opens)),
        Change::delete(found.from, found.to),
        Change::insert(after, Slice::from_tokens(&closes)),
    ]))
}

pub fn shortcuts() -> Extension {
    input_rules([InputRule::new(opens_task, task_from_paragraph)])
}

#[cfg(test)]
mod tests {
    use markraft_core::commands::{insert_text, undo_input_rule};

    use super::super::testing::{after, state, written};

    fn typed(note: &str, text: &str) -> String {
        let typing = text.chars().fold(state(note), |state, letter| {
            after(&state, insert_text(&letter.to_string())(&state))
        });
        written(&typing)
    }

    #[test]
    fn a_box_at_the_start_of_a_paragraph_makes_a_task() {
        assert_eq!(typed("@", "[ ] a"), "- [ ] a@");
        assert_eq!(typed("@b", "[] "), "- [ ] @b");
        assert_eq!(typed("@", "[X] a"), "- [x] a@");
        assert_eq!(typed("- @", "[ ] a"), "- [ ] a@");
    }

    #[test]
    fn a_box_elsewhere_stays_text() {
        assert_eq!(typed("a @", "[ ] "), "a [ ] @");
        assert_eq!(typed("# @", "[ ] a"), "# [ ] a@");
    }

    #[test]
    fn a_task_made_by_mistake_goes_back_to_what_was_typed() {
        let task = "[ ] ".chars().fold(state("@"), |state, letter| {
            after(&state, insert_text(&letter.to_string())(&state))
        });
        assert!(!written(&after(&task, undo_input_rule()(&task))).starts_with('-'));
    }
}

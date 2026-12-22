//! Replacing find hits as if the replacement were typed over each one.
//!
//! A hit is reading text, so its source can hold delimiters the reader does
//! not see. The replacement is typed over a [`ReadingSelection`] of the hit:
//! it takes the styles of the hit's first character, a span the hit empties
//! goes with its spelling, and a span the hit only reaches into keeps it —
//! `alpha **bold** beta` with `alpha bold` replaced by `XX` reads `XX beta`.
//! The replacement is typed text, so Markdown in it is read as Markdown.
//!
//! An atom's label is the author's text where [`atom_label_attr`] names the
//! attribute that holds it: a hit that starts in such a label writes the
//! replacement into the label, and one that ends in it keeps the rest of the
//! label, so the link or the picture itself stays. A hit that starts or ends
//! inside any other substitution — part of an entity's characters, part of an
//! emoji — cannot be typed over and is skipped.

use std::ops::Range;

use markraft_core::commands::{self, Command};
use markraft_core::kind::reading::{MatchMapping, ReadingMatch, ShownText, atom_label_attr};
use markraft_core::kind::{DocTypes, ReadingSelection, chains};
use markraft_core::protocol::{IsolateHistory, event, isolate};
use markraft_core::{
    Change, ChangeSet, EditorState, Fragment, ReplacementStyle, Selection, Slice, TrackMode,
    TransactionSpec,
};

/// The edit that replaces some hits, and how many it replaced.
pub(crate) struct Replacement {
    /// One undoable edit, with the caret after the last replacement.
    pub(crate) spec: TransactionSpec,
    pub(crate) replaced: usize,
    /// Hits that start or end inside a substitution that cannot be edited.
    pub(crate) skipped: usize,
}

/// Replace each of `hits` by its text. `None` when none could be replaced.
/// `shown` must be the reading text of `state` that the hits were found in.
pub(crate) fn replace(
    state: &EditorState,
    types: &DocTypes,
    shown: &ShownText,
    hits: &[(ReadingMatch, String)],
) -> Option<Replacement> {
    replace_by(state, types, shown, hits, true)
}

/// [`replace`], with the hits that are plain text replaced together when
/// `together` is set. Typing over each in turn gives the same document; it is
/// kept apart so that a test can hold the two to that.
fn replace_by(
    state: &EditorState,
    types: &DocTypes,
    shown: &ShownText,
    hits: &[(ReadingMatch, String)],
    together: bool,
) -> Option<Replacement> {
    let mut scratch = state.clone();
    let mut total = Sequence::default();
    let mut replaced = 0;
    let mut skipped = 0;
    // Where the last hit that was replaced ended, for the caret.
    let mut last_end: Option<usize> = None;
    // Typing over a hit costs two updates of the whole state, so over the
    // hits of a long note it is quadratic. Most hits are plain text, where
    // typing over them is one replacement of their characters: those are one
    // update together, and only the rest are typed.
    let mut typed_hits: Vec<&(ReadingMatch, String)> = Vec::new();
    let mut plain = Vec::new();
    for entry in hits {
        match together
            .then(|| plain_change(state, &entry.0, &entry.1))
            .flatten()
        {
            Some(change) => plain.push((change, entry.0.document.0.end)),
            None => typed_hits.push(entry),
        }
    }
    if !plain.is_empty() {
        let ends: Vec<usize> = plain.iter().map(|(_, end)| *end).collect();
        let spec = TransactionSpec::new().changes(plain.into_iter().map(|(change, _)| change));
        match state.update([spec]) {
            Ok(edit) => {
                total.push(edit.changes().clone())?;
                scratch = edit.state().clone();
                replaced += ends.len();
                last_end = ends.into_iter().max();
            }
            // Refused as one edit: each is typed, and refused or not by itself.
            Err(_) => typed_hits = hits.iter().collect(),
        }
    }
    // From the last hit back, so an edit never moves a hit still to come;
    // positions are mapped anyway, for the corrections each edit triggers.
    for (hit, text) in typed_hits.into_iter().rev() {
        let replacement = plan(state, types, shown, hit, text)
            .and_then(|steps| run(steps, &scratch, &total, types));
        // A hit is replaced whole or left as it was: its steps reach the
        // total only when every one of them ran.
        let Some((changes, after)) = replacement else {
            skipped += 1;
            continue;
        };
        for changes in changes {
            total.push(changes)?;
        }
        scratch = after;
        replaced += 1;
        last_end = last_end.max(Some(hit.document.0.end));
    }
    let total = total.finish()?;
    let doc = total.apply(state.doc()).ok()?;
    // After the last replacement, where Replace leaves the caret for the next hit.
    let caret = last_end
        .and_then(|end| total.map_pos(end, 1, TrackMode::Simple))
        .unwrap_or(0)
        .min(doc.content_size());
    let spec = TransactionSpec::new()
        .change_set(total)
        .selection(Selection::near(state.schema(), &doc, caret, -1))
        .user_event(event::INPUT)
        .annotate(isolate(IsolateHistory::Both))
        .scroll_into_view();
    Some(Replacement {
        spec,
        replaced,
        skipped,
    })
}

/// The change that replaces `hit` by `text` where that is all typing over it
/// does: the hit is literal characters with no hidden syntax among them, and
/// the text is one line. An empty text is typed, as deleting can empty a span.
fn plain_change(state: &EditorState, hit: &ReadingMatch, text: &str) -> Option<Change> {
    if hit.mapping != MatchMapping::Exact || text.is_empty() || text.contains('\n') {
        return None;
    }
    let range = &hit.document.0;
    let schema = state.schema();
    // The marks of the hit's first character, which typing over it keeps.
    let resolved = state.doc().resolve(range.start + 1).ok()?;
    let parent = schema.node_type(resolved.parent().type_id());
    let marks = resolved
        .marks(schema)
        .filter(|mark| parent.allows_mark_in_content(mark.ty));
    Some(Change::replace(
        range.start,
        range.end,
        Slice::from_fragment(Fragment::from_node(schema.text_marked(text, marks))),
    ))
}

/// Run the steps of one hit on `scratch`, the document `total` produced. The
/// changes each made, in order, and the state after the last. `None` when a
/// step could not run or the hit changed nothing.
fn run(
    steps: Vec<Step>,
    scratch: &EditorState,
    total: &Sequence,
    types: &DocTypes,
) -> Option<(Vec<ChangeSet>, EditorState)> {
    let mut state = scratch.clone();
    let mut made: Vec<ChangeSet> = Vec::new();
    for step in steps {
        // A step is in the positions of the document the hits were found in:
        // through every earlier hit's changes, then this hit's own.
        let step = step.map(|pos, assoc| {
            made.iter()
                .try_fold(total.map_pos(pos, assoc)?, |pos, changes| {
                    changes.map_pos(pos, assoc, TrackMode::Simple)
                })
        })?;
        if let Some((changes, next)) = step.run(&state, types)? {
            made.push(changes);
            state = next;
        }
    }
    (!made.is_empty()).then_some((made, state))
}

/// Changes made one after another, kept as a few composed runs.
///
/// Composing each change into one running total costs the total's size every
/// time, which is quadratic over the hits of a long note. Runs are merged
/// only with a run of their own size, so each change is composed a
/// logarithmic number of times.
#[derive(Default)]
struct Sequence {
    /// The runs, earliest first, with how many changes each holds.
    runs: Vec<(usize, ChangeSet)>,
}

impl Sequence {
    fn push(&mut self, changes: ChangeSet) -> Option<()> {
        let mut run = (1, changes);
        while self.runs.last().is_some_and(|(count, _)| *count <= run.0) {
            let (count, earlier) = self.runs.pop()?;
            run = (count + run.0, earlier.compose(&run.1).ok()?);
        }
        self.runs.push(run);
        Some(())
    }

    /// `pos` in the first document, where it is after every change.
    fn map_pos(&self, pos: usize, assoc: i32) -> Option<usize> {
        self.runs.iter().try_fold(pos, |pos, (_, changes)| {
            changes.map_pos(pos, assoc, TrackMode::Simple)
        })
    }

    /// Every change as one. `None` when there is none.
    fn finish(self) -> Option<ChangeSet> {
        let mut runs = self.runs.into_iter().rev();
        let (_, mut total) = runs.next()?;
        for (_, earlier) in runs {
            total = earlier.compose(&total).ok()?;
        }
        Some(total)
    }
}

/// One edit a hit is made of, in the positions of the document it was found in.
enum Step {
    /// Type `text` over the reading text in `range`, deleting it when empty.
    Type { range: Range<usize>, text: String },
    /// Set the label of the atom at `at`. An empty label removes the atom
    /// when `removes` says the atom is nothing without one.
    Label {
        at: usize,
        attr: &'static str,
        label: String,
        removes: bool,
    },
}

impl Step {
    /// This step with its positions mapped by `map`, which takes a position
    /// and the side it stays on.
    fn map(self, map: impl Fn(usize, i32) -> Option<usize>) -> Option<Step> {
        Some(match self {
            Step::Type { range, text } => {
                let start = map(range.start, 1)?;
                let end = map(range.end, -1)?;
                Step::Type {
                    range: start..end.max(start),
                    text,
                }
            }
            Step::Label {
                at,
                attr,
                label,
                removes,
            } => Step::Label {
                at: map(at, 1)?,
                attr,
                label,
                removes,
            },
        })
    }

    /// Run this step on `state`. The changes it made and the state after
    /// them, `Some(None)` when it has nothing to do, and `None` when it
    /// could not run.
    fn run(
        self,
        state: &EditorState,
        types: &DocTypes,
    ) -> Option<Option<(ChangeSet, EditorState)>> {
        match self {
            Step::Type { range, text } => {
                if range.is_empty() && text.is_empty() {
                    return Some(None);
                }
                let selection = match types.syntax {
                    Some(syntax) => ReadingSelection::selection(range.start, range.end, syntax),
                    None => Selection::text(range.start, range.end),
                };
                // Moving the selection settles the line it leaves, which can
                // change the document: those changes are part of this step.
                let select = state
                    .update([TransactionSpec::new().selection(selection)])
                    .ok()?;
                let selected = select.state().clone();
                let spec = typed(types, &text)(&selected)?;
                let typing = selected.update([spec]).ok()?;
                let changes = if select.doc_changed() {
                    select.changes().compose(typing.changes()).ok()?
                } else {
                    typing.changes().clone()
                };
                Some(Some((changes, typing.state().clone())))
            }
            Step::Label {
                at,
                attr,
                label,
                removes,
            } => {
                let node = state.doc().node_at(at)?;
                let slice = if label.is_empty() && removes {
                    Slice::empty()
                } else {
                    let attrs = node.attrs().with(attr, label.as_str());
                    Slice::from_fragment(Fragment::from_node(node.with_attrs(attrs)))
                };
                let spec = TransactionSpec::new().changes([Change::replace(
                    at,
                    at + node.node_size(),
                    slice,
                )]);
                let edit = state.update([spec]).ok()?;
                Some(Some((edit.changes().clone(), edit.state().clone())))
            }
        }
    }
}

/// What typing `text` over the selection does: the selection deleted when
/// it is empty, its lines made blocks where it has line endings.
fn typed(types: &DocTypes, text: &str) -> Command {
    if text.is_empty() {
        commands::replace_selection_as(
            Slice::empty(),
            ReplacementStyle::Receiving,
            event::DELETE_SELECTION,
        )
    } else if text.contains('\n') {
        chains::insert_plain(types, text)
    } else {
        // Not `insert_plain`: it reads a lone `#` as a heading level, which a
        // replacement is not asking for.
        commands::insert_text(text)
    }
}

/// The steps that replace `hit` by `text`, or `None` when it starts or ends
/// inside a substitution whose characters cannot be edited one by one.
fn plan(
    state: &EditorState,
    types: &DocTypes,
    shown: &ShownText,
    hit: &ReadingMatch,
    text: &str,
) -> Option<Vec<Step>> {
    let range = hit.shown.0.clone();
    let label_at = |index: usize| -> Result<Option<Label>, ()> {
        let Some((stretch, document)) = shown.substitution_at(index) else {
            return Ok(None);
        };
        let at = document.0.start;
        let editable = state
            .doc()
            .node_at(at)
            .filter(|node| document.0.end == at + node.node_size())
            .and_then(|node| atom_label_attr(types, &node));
        match editable {
            Some(attr) => Ok(Some(Label {
                stretch: stretch.0.clone(),
                at,
                attr,
                // A picture with no alt text is still the picture; a wiki
                // link whose alias the hit took whole goes with it, as a
                // link's text replaced whole takes the link.
                removes: state
                    .doc()
                    .node_at(at)
                    .is_some_and(|node| Some(node.type_id()) != types.image),
                text: shown
                    .text()
                    .chars()
                    .skip(stretch.0.start)
                    .take(stretch.0.len())
                    .collect(),
            })),
            None if range.start <= stretch.0.start && stretch.0.end <= range.end => {
                // Covered whole, as an entity always is: typed over like text.
                Ok(None)
            }
            None => Err(()),
        }
    };
    let first = label_at(range.start).ok()?;
    let last = label_at(range.end - 1).ok()?;
    // A label the hit covers whole and does not start in goes with the hit,
    // as a link's text replaced whole takes the link with it.
    let last = last.filter(|label| {
        range.end < label.stretch.end
            && first
                .as_ref()
                .is_none_or(|first| first.stretch != label.stretch)
    });
    let mut steps = Vec::new();
    let end = last.as_ref().map_or(hit.document.0.end, |label| label.at);
    if let Some(label) = &last {
        steps.push(Step::Label {
            at: label.at,
            attr: label.attr,
            removes: label.removes,
            label: label
                .text
                .chars()
                .skip(range.end - label.stretch.start)
                .collect(),
        });
    }
    match first {
        Some(label) => {
            let before: String = label
                .text
                .chars()
                .take(range.start - label.stretch.start)
                .collect();
            let after: String = if range.end <= label.stretch.end {
                label
                    .text
                    .chars()
                    .skip(range.end - label.stretch.start)
                    .collect()
            } else {
                String::new()
            };
            let after_atom = label.at + 1;
            if range.end > label.stretch.end && after_atom < end {
                steps.push(Step::Type {
                    range: after_atom..end,
                    text: String::new(),
                });
            }
            steps.push(Step::Label {
                at: label.at,
                attr: label.attr,
                removes: label.removes,
                label: format!("{before}{text}{after}"),
            });
        }
        None => steps.push(Step::Type {
            range: hit.document.0.start..end,
            text: text.to_owned(),
        }),
    }
    Some(steps)
}

/// An atom label a hit reaches into.
struct Label {
    /// The label's characters in the reading text.
    stretch: Range<usize>,
    /// Where the atom is.
    at: usize,
    /// The attribute that holds the label.
    attr: &'static str,
    /// Whether the atom goes when its label is emptied.
    removes: bool,
    /// The label as it reads.
    text: String,
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;
    use crate::search::{self, FindQuery};
    use markraft_commonmark::{
        commonmark_doc_type_names, commonmark_extensions, commonmark_schema, from_markdown,
        to_markdown,
    };
    use markraft_core::history::{HistoryConfig, history, undo, undo_depth};
    use markraft_core::kind::conceal::Reveal;
    use markraft_core::projection::projection_of;
    use markraft_core::{EditorStateConfig, Extension};

    fn open(source: &str) -> (EditorState, DocTypes) {
        let schema = commonmark_schema();
        let doc = from_markdown(&schema, source).expect("valid Markdown");
        let types = DocTypes::from_schema_names(&schema, &commonmark_doc_type_names());
        let state =
            EditorState::create(EditorStateConfig::new(schema.clone()).doc(doc).extensions(
                Extension::all([
                    markraft_core::projection::projection(),
                    history(HistoryConfig::default()),
                    commonmark_extensions(&schema),
                ]),
            ))
            .expect("a valid state");
        (state, types)
    }

    /// Replace every hit of `query` in `source` by `template`, and the
    /// Markdown that results.
    fn replace_all(source: &str, query: FindQuery, template: &str) -> (String, usize, usize) {
        let (state, types) = open(source);
        let (after, replaced, skipped) = replace_in(&state, &types, &query, template);
        (
            to_markdown(after.schema(), after.doc())
                .trim_end()
                .to_owned(),
            replaced,
            skipped,
        )
    }

    fn replace_in(
        state: &EditorState,
        types: &DocTypes,
        query: &FindQuery,
        template: &str,
    ) -> (EditorState, usize, usize) {
        let together = replace_how(state, types, query, template, true);
        let each = replace_how(state, types, query, template, false);
        assert_eq!(
            to_markdown(together.0.schema(), together.0.doc()),
            to_markdown(each.0.schema(), each.0.doc()),
            "replacing plain hits together and typing over each must agree"
        );
        assert_eq!((together.1, together.2), (each.1, each.2));
        together
    }

    fn replace_how(
        state: &EditorState,
        types: &DocTypes,
        query: &FindQuery,
        template: &str,
        together: bool,
    ) -> (EditorState, usize, usize) {
        let projection = projection_of(state);
        let shown = ShownText::build(&projection, types, &Reveal::nothing());
        let hits: Vec<_> = search::search(&shown, query)
            .expect("a valid query")
            .into_iter()
            .map(|found| {
                let text = found.expand(template, query.regex);
                (found.hit, text)
            })
            .collect();
        let Some(replacement) = replace_by(state, types, &shown, &hits, together) else {
            return (state.clone(), 0, hits.len());
        };
        let after = state.update([replacement.spec]).unwrap().state().clone();
        (after, replacement.replaced, replacement.skipped)
    }

    #[test]
    fn plain_text_is_replaced_and_markup_around_it_stays() {
        assert_eq!(
            replace_all("one **bold** and bold", "bold".into(), "big"),
            ("one **big** and big".into(), 2, 0)
        );
    }

    #[test]
    fn a_hit_across_hidden_syntax_takes_the_style_of_its_first_character() {
        assert_eq!(
            replace_all("alpha **bold** beta", "alpha bold".into(), "XX YY"),
            ("XX YY beta".into(), 1, 0)
        );
        assert_eq!(
            replace_all("alpha **bold** beta", "bold beta".into(), "XX YY"),
            ("alpha **XX YY**".into(), 1, 0)
        );
        assert_eq!(
            replace_all(
                "see [Notebook](https://example.com) here",
                "see Note".into(),
                "XX YY"
            ),
            ("XX YY[book](https://example.com) here".into(), 1, 0)
        );
    }

    #[test]
    fn the_replacement_is_typed_so_markdown_in_it_is_read() {
        assert_eq!(
            replace_all("say word", "word".into(), "**word**"),
            ("say **word**".into(), 1, 0)
        );
    }

    #[test]
    fn an_empty_replacement_deletes_and_takes_an_emptied_span_with_it() {
        assert_eq!(
            replace_all("keep **gone** keep", " gone".into(), ""),
            ("keep keep".into(), 1, 0)
        );
    }

    #[test]
    fn a_wiki_link_label_is_replaced_and_its_target_stays() {
        assert_eq!(
            replace_all("see [[Notes|Notebook]] now", "Notebook".into(), "Journal"),
            ("see [[Notes|Journal]] now".into(), 1, 0)
        );
        assert_eq!(
            replace_all("see [[Notes|Notebook]] now", "book".into(), "let"),
            ("see [[Notes|Notelet]] now".into(), 1, 0)
        );
        assert_eq!(
            replace_all("see [[Notes]] now", "Notes now".into(), "X"),
            ("see [[Notes|X]]".into(), 1, 0)
        );
        assert_eq!(
            replace_all("see [[Notes|Notebook]] now", "see Note".into(), "X "),
            ("X [[Notes|book]] now".into(), 1, 0)
        );
    }

    #[test]
    fn an_entity_is_replaced_whole() {
        assert_eq!(
            replace_all("salt &amp; pepper", "&".into(), "and"),
            ("salt and pepper".into(), 1, 0)
        );
    }

    #[test]
    fn regular_expression_groups_fill_the_template() {
        let query = FindQuery {
            text: r"(\d{4})-(\d{2})".into(),
            regex: true,
            ..FindQuery::default()
        };
        assert_eq!(
            replace_all("from 2026-12 to 2027-01", query, "$2/$1"),
            ("from 12/2026 to 01/2027".into(), 2, 0)
        );
    }

    #[test]
    fn options_narrow_what_matches() {
        let case = FindQuery {
            text: "Cat".into(),
            case_sensitive: true,
            ..FindQuery::default()
        };
        assert_eq!(
            replace_all("Cat cat", case, "Dog"),
            ("Dog cat".into(), 1, 0)
        );
        let word = FindQuery {
            text: "cat".into(),
            whole_word: true,
            ..FindQuery::default()
        };
        assert_eq!(
            replace_all("cat catalog concat cat", word, "dog"),
            ("dog catalog concat dog".into(), 2, 0)
        );
    }

    #[test]
    fn a_hit_never_reaches_into_the_next_block() {
        let query = FindQuery {
            text: r"end\s+next".into(),
            regex: true,
            ..FindQuery::default()
        };
        let (state, types) = open("the end\n\nnext one");
        let shown = ShownText::build(&projection_of(&state), &types, &Reveal::nothing());
        assert!(search::search(&shown, &query).unwrap().is_empty());
    }

    #[test]
    fn an_invalid_pattern_is_an_error() {
        let query = FindQuery {
            text: "(".into(),
            regex: true,
            ..FindQuery::default()
        };
        let (state, types) = open("text");
        let shown = ShownText::build(&projection_of(&state), &types, &Reveal::nothing());
        assert!(search::search(&shown, &query).is_err());
    }

    #[test]
    fn replace_all_is_one_undo_step() {
        let (state, types) = open("a b a b a\n\na again");
        let depth = undo_depth(&state);
        let (after, replaced, _) = replace_in(&state, &types, &"a".into(), "z");
        assert_eq!(replaced, 6);
        assert_eq!(
            to_markdown(after.schema(), after.doc()).trim_end(),
            "z b z b z\n\nz zgzin"
        );
        assert_eq!(undo_depth(&after), depth + 1);
        let undone = after
            .update([undo(&after).unwrap()])
            .unwrap()
            .state()
            .clone();
        assert_eq!(undone.doc(), state.doc());
    }

    #[test]
    fn a_picture_keeps_its_place_when_its_alt_text_is_emptied() {
        assert_eq!(
            replace_all("![logo](a.png) text", "logo".into(), ""),
            ("![](a.png) text".into(), 1, 0)
        );
        assert_eq!(
            replace_all("![logo](a.png) text", "logo".into(), "icon"),
            ("![icon](a.png) text".into(), 1, 0)
        );
    }

    // Selecting the next hit settles the line the last replacement was typed
    // in, and that settling is part of the edit.
    #[test]
    fn a_replacement_that_its_line_settles_is_still_one_edit() {
        let (state, types) = open("# a title\n\n> a quote");
        let (after, replaced, skipped) = replace_in(&state, &types, &"a".into(), "# z");
        assert_eq!((replaced, skipped), (2, 0));
        let undone = after
            .update([undo(&after).unwrap()])
            .unwrap()
            .state()
            .clone();
        assert_eq!(undone.doc(), state.doc());
    }

    // An entity that reads as two characters cannot take a replacement for
    // one of them.
    #[test]
    fn a_hit_on_part_of_an_entity_is_skipped_and_counted() {
        assert_eq!(
            replace_all("f &fjlig; f", "f".into(), "x"),
            ("x &fjlig; x".into(), 2, 1)
        );
        assert_eq!(
            replace_all("a &fjlig; b", "fj".into(), "x"),
            ("a x b".into(), 1, 0)
        );
    }

    #[test]
    fn many_changes_compose_in_any_grouping() {
        let source = "a b ".repeat(37);
        let (text, replaced, _) = replace_all(source.trim_end(), "a".into(), "long");
        assert_eq!(replaced, 37);
        assert_eq!(text, "long b ".repeat(37).trim_end());
    }

    // A match that would run on into the next block is no hit, and it does
    // not hide the hit that starts inside it.
    #[test]
    fn a_pattern_is_matched_one_block_at_a_time() {
        let query = FindQuery {
            text: r"\w+\s+\w+".into(),
            regex: true,
            ..FindQuery::default()
        };
        assert_eq!(
            replace_all("foo\n\nbar baz", query, "X"),
            ("foo\n\nX".into(), 1, 0)
        );
        let query = FindQuery {
            text: "^.".into(),
            regex: true,
            ..FindQuery::default()
        };
        assert_eq!(
            replace_all("中文\n\nab", query, "X"),
            ("X文\n\nXb".into(), 2, 0)
        );
    }

    // Every case here goes both ways in `replace_in`, which holds the two to
    // one result.
    #[test]
    fn plain_hits_replaced_together_read_as_if_typed() {
        for (source, find, with) in [
            ("one **bold** and bold, *bold* `bold`", "bold", "big"),
            ("- [ ] a task\n- a\n\n> a quote\n\n# a", "a", "z z"),
            ("| a | b |\n|---|---|\n| a | c |", "a", "**z**"),
            ("b a b", "b", "- z"),
            ("one a two a", "a", "**"),
            ("x ~~a~~ [a](u) ==a==", "a", "_q_"),
            ("```\nlet a = 1;\n```\n\na", "a", "*"),
        ] {
            replace_all(source, find.into(), with);
        }
    }
}

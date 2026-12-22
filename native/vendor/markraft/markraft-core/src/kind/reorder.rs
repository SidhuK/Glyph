//! Moving whole blocks past their neighbours.
//!
//! The blocks that move are the run of siblings the selection touches, widened
//! the way a linewise delete widens: a run that is all its parent holds becomes
//! the parent, so a container is never left empty. A list item is one more such
//! unit. Its first block is what its marker is written beside, so nothing moves
//! past that block and a selection starting in it stands for the whole item.

use std::ops::Range;

use super::DocTypes;
use crate::change::Change;
use crate::commands::{Command, Direction, command, resolve_changes};
use crate::fragment::Fragment;
use crate::node::Node;
use crate::pos::ResolvedPos;
use crate::protocol::event;
use crate::schema::Schema;
use crate::selection::Selection;
use crate::slice::Slice;
use crate::state::{EditorState, TransactionSpec};

/// Move the blocks the selection touches one place towards `dir`.
///
/// * Among siblings the blocks trade places with the neighbour on that side.
/// * Items at the edge of a list leave it. From a nested list they become items
///   of the list around it, beside the item they were under. From any other
///   list they pass the block beside the list and stay a list of their own.
/// * A block at the edge of a quote, or of another container that is not a
///   list, comes out on that side of it.
/// * Table rows trade places inside their table. The first row is the header:
///   it stays, and no row moves above it.
///
/// The selection stays on the text it was on. The command does not apply where
/// there is nowhere to go, such as the first block of the document.
pub fn move_blocks(types: &DocTypes, dir: Direction) -> Command {
    let types = types.clone();
    command(move |state| {
        let doc = state.doc();
        let selection = state.selection();
        let from = doc.resolve(selection.from(doc)).ok()?;
        let to = doc.resolve(selection.to(doc)).ok()?;
        let up = dir == Direction::Backward;
        let moved = match rows(&types, &from, &to) {
            Some(rows) => rows.swap(up, 1)?,
            None => blocks(state, &types, &from, &to)?.moved(state.schema(), &types, up)?,
        };
        moved.spec(state)
    })
}

/// A run of sibling nodes: children `first..end` of the ancestor of `at` at
/// `depth`.
struct Run<'a> {
    at: &'a ResolvedPos,
    depth: usize,
    first: usize,
    end: usize,
}

/// Where a run goes: `content` replaces nothing at `to` once `unit` is deleted,
/// both in the positions of the document before the move.
struct Moved {
    unit: Range<usize>,
    to: usize,
    content: Fragment,
    /// How far the moved text sits from the start of `content`, less how far it
    /// sat from the start of `unit`: 1 where a list is put around items, -1
    /// where one is taken from around them.
    shift: isize,
}

/// The rows the selection touches, when all of it sits in one table.
fn rows<'a>(types: &DocTypes, from: &'a ResolvedPos, to: &ResolvedPos) -> Option<Run<'a>> {
    let table = types.table?;
    let depth = (0..from.depth())
        .rev()
        .find(|depth| from.node(*depth).type_id() == table)?;
    let inside = to.depth() > depth && to.start(depth) == from.start(depth);
    inside.then(|| Run {
        at: from,
        depth,
        first: from.index(depth),
        end: to.index(depth) + 1,
    })
}

/// The blocks the selection touches, widened to the unit that moves.
fn blocks<'a>(
    state: &EditorState,
    types: &DocTypes,
    from: &'a ResolvedPos,
    to: &ResolvedPos,
) -> Option<Run<'a>> {
    let range = from.block_range(state.schema(), to, None)?;
    let mut run = Run {
        at: from,
        depth: range.depth(),
        first: range.start_index(),
        end: range.end_index(),
    };
    while run.depth > 0 {
        let parent = run.parent();
        let whole = run.first == 0 && run.end == parent.child_count();
        let heads_item = run.first == 0 && types.is_item(parent.type_id());
        if !whole && !heads_item {
            break;
        }
        run.depth -= 1;
        run.first = from.index(run.depth);
        run.end = run.first + 1;
    }
    Some(run)
}

impl Run<'_> {
    fn parent(&self) -> &Node {
        self.at.node(self.depth)
    }

    /// The position before the parent's child `index`, or after its last one.
    fn before(&self, index: usize) -> usize {
        let parent = self.parent();
        self.at.start(self.depth)
            + (0..index)
                .map(|child| parent.child(child).node_size())
                .sum::<usize>()
    }

    fn unit(&self) -> Range<usize> {
        self.before(self.first)..self.before(self.end)
    }

    fn nodes(&self) -> Vec<Node> {
        (self.first..self.end)
            .map(|index| self.parent().child(index).clone())
            .collect()
    }

    /// The neighbour on the side the run moves to.
    fn neighbour(&self, up: bool) -> Option<usize> {
        if up {
            self.first.checked_sub(1)
        } else {
            (self.end < self.parent().child_count()).then_some(self.end)
        }
    }

    /// The run on the far side of its neighbour, which has to be at index
    /// `fixed` or later.
    fn swap(&self, up: bool, fixed: usize) -> Option<Moved> {
        let neighbour = self.neighbour(up)?;
        if self.first < fixed || neighbour < fixed {
            return None;
        }
        Some(Moved {
            unit: self.unit(),
            to: self.before(neighbour + usize::from(!up)),
            content: Fragment::from_nodes(self.nodes()),
            shift: 0,
        })
    }

    fn moved(&self, schema: &Schema, types: &DocTypes, up: bool) -> Option<Moved> {
        let parent = self.parent();
        let in_item = types.is_item(parent.type_id());
        match self.neighbour(up) {
            // Nothing passes the block an item's marker is written beside.
            Some(0) if in_item => self.out_of_item(types, up),
            Some(_) => self.swap(up, 0),
            None if self.depth == 0 => None,
            None if in_item => self.out_of_item(types, up),
            None if types.is_list(parent.type_id()) => self.out_of_list(types, up),
            None => self.out_of_container(schema, up),
        }
    }

    /// A nested list at the edge of its item: its items become items of the
    /// list around, on that side of the item.
    fn out_of_item(&self, types: &DocTypes, up: bool) -> Option<Moved> {
        let list = self.only().filter(|node| types.is_list(node.type_id()))?;
        Some(Moved {
            unit: self.unit(),
            to: self.outside(self.depth, up),
            content: list.content().clone(),
            shift: -1,
        })
    }

    /// Items at the edge of their list.
    fn out_of_list(&self, types: &DocTypes, up: bool) -> Option<Moved> {
        let list = self.parent();
        let outer = Run {
            at: self.at,
            depth: self.depth.checked_sub(1)?,
            first: self.at.index(self.depth - 1),
            end: self.at.index(self.depth - 1) + 1,
        };
        let items = Fragment::from_nodes(self.nodes());
        if types.is_item(outer.parent().type_id()) {
            return Some(Moved {
                unit: self.unit(),
                to: self.outside(outer.depth, up),
                content: items,
                shift: 0,
            });
        }
        let neighbour = outer.neighbour(up)?;
        Some(Moved {
            unit: self.unit(),
            to: outer.before(neighbour + usize::from(!up)),
            content: Fragment::from_node(list.copy(items)),
            shift: 1,
        })
    }

    /// A block at the edge of a container that is neither a list nor an item.
    fn out_of_container(&self, schema: &Schema, up: bool) -> Option<Moved> {
        // An isolating container keeps what it holds.
        if schema.node_type(self.parent().type_id()).is_isolating() {
            return None;
        }
        Some(Moved {
            unit: self.unit(),
            to: self.outside(self.depth, up),
            content: Fragment::from_nodes(self.nodes()),
            shift: 0,
        })
    }

    fn only(&self) -> Option<&Node> {
        (self.end == self.first + 1).then(|| self.parent().child(self.first))
    }

    /// The position beside the ancestor at `depth`, on the side moved to.
    fn outside(&self, depth: usize, up: bool) -> usize {
        if up {
            self.at.before(depth)
        } else {
            self.at.after(depth)
        }
    }
}

impl Moved {
    fn spec(self, state: &EditorState) -> Option<TransactionSpec> {
        let Moved {
            unit,
            to,
            content,
            shift,
        } = self;
        let doc = state.doc();
        let selection = state.selection();
        let landed = if to <= unit.start {
            to
        } else {
            to - (unit.end - unit.start)
        };
        let carried = |pos: usize| {
            let within = pos.clamp(unit.start, unit.end) - unit.start;
            (landed + within).saturating_add_signed(shift)
        };
        let (set, after) = resolve_changes(
            state,
            vec![
                Change::delete(unit.start, unit.end),
                Change::insert(to, Slice::from_fragment(content)),
            ],
        )?;
        let moved = match selection {
            Selection::Text { anchor, head } => Selection::text(carried(*anchor), carried(*head)),
            Selection::Node { pos } => Selection::node(carried(*pos)),
            _ => Selection::near(state.schema(), &after, carried(selection.from(doc)), 1),
        };
        moved.check(&after, state.schema()).ok()?;
        Some(
            TransactionSpec::new()
                .change_set(set)
                .selection(moved)
                .user_event(event::MOVE)
                .scroll_into_view(),
        )
    }
}

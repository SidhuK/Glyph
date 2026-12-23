//! Layout and painting, driven by the document's [`Projection`].
//!
//! One [`LayoutLine`] is laid out per projection [`Line`]: a textblock or a
//! block-level leaf. A line's text may hold newlines — a code block is one
//! textblock — so a line is shaped into one [`LayoutRow`] per newline-separated
//! row, each of which may wrap further.
//!
//! Every geometry query is in visible `char` offsets. The projection retained
//! by each layout maps document positions past hidden inline boundaries.
//!
//! Inline objects reserve measured advances in the shaped text. Visual rows
//! retain their own height and baseline so tall content affects only the row
//! containing it; text, decorations, and objects share that row geometry.

use crate::style::EditorStyle;
use crate::{CaretShape, EditorView, Scrollbar, caret};
use gpui::{prelude::*, *};
use markraft_core::commands::ColumnAlignment;
use markraft_core::kind::SourceHighlight;
use markraft_core::kind::conceal::{Reveal, Shown};
use markraft_core::kind::{Align, DocTypes};
use markraft_core::projection::{Line, LineKind, Projection, Run, RunContent};
use markraft_core::{MarkSet, Node};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;
use unicode_segmentation::UnicodeSegmentation;

mod atoms;
mod breaking;
mod chrome;
#[cfg(test)]
mod equation_tests;
mod inline_object;
#[cfg(test)]
mod interaction_tests;
mod layout_line;
mod lines;
mod paint;
mod runs;
mod shape;
mod table;
#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests;
mod text_layout;

pub(crate) use self::layout_line::{LayoutLine, selection_anchor_row};
pub(crate) use self::lines::{Lines, kept_ends};
pub(crate) use self::shape::ShapeInput;
#[cfg(test)]
pub(crate) use self::shape::shape;
pub(crate) use self::table::{TableScroll, cell_under, merge_row_centers};

use self::atoms::*;
use self::breaking::*;
use self::chrome::*;
use self::inline_object::*;
use self::layout_line::*;
use self::paint::*;
use self::runs::*;
use self::shape::*;
use self::table::*;

/// A block caret over text is translucent rather than inverted: the run under it keeps
/// its own colour, weight and syntax highlighting, which repainting one grapheme would
/// have to reproduce.
const BLOCK_CARET_ALPHA: f32 = 0.42;
/// How wide a block caret is where there is no grapheme to cover, past the last one of a
/// line, as a share of the row's line height.
const EMPTY_BLOCK_CARET_RATIO: f32 = 0.4;
const CARET_THICKNESS: Pixels = px(2.);

/// How large superscript and subscript are drawn, and how far a superscript's
/// row is raised and a subscript's lowered, as shares of the line's font size.
const SUPERSCRIPT_SCALE: f32 = 0.72;
const SUPERSCRIPT_LIFT: f32 = 0.3;
const SUBSCRIPT_DROP: f32 = 0.18;
const INLINE_CODE_PADDING: Pixels = px(5.);
const NUMBER_GAP: Pixels = px(6.);

/// Labels for inline atoms use a compact pill in the visual row's text band.
const PILL_SCALE: f32 = 0.82;
const PILL_PADDING: Pixels = px(7.);
const PILL_ICON: Pixels = px(13.);
const PILL_ICON_GAP: Pixels = px(5.);
/// The widest a drawn atom may grow, as a share of the column.
const PILL_MAX_RATIO: f32 = 0.9;

/// The tallest the frame of a picture still being fetched is held open for.
const LOADING_FRAME_MAX_HEIGHT: Pixels = px(320.);
/// The widest a picture still being fetched is held open for. Its own size is not
/// known until it arrives, so the frame only has to read as a picture's place.
const LOADING_FRAME_MAX_WIDTH: Pixels = px(480.);
/// The face of the editor's own chrome — a pill's label, an emoji atom —,
/// which stays the system's whatever [`EditorStyle::font_family`] the note's
/// text is set in.
const UI_FONT: &str = ".SystemUIFont";
/// The rounded system design, which has no italic of its own.
const ROUNDED_FONT: &str = ".AppleSystemUIFontRounded";
const CODE_PADDING: Pixels = px(12.);
/// How far a code block's panel reaches above and below its text. It spells no
/// fences, focused or not, so this is padding and nothing else,
/// and the caret coming or going never changes the block's height.
const CODE_INSET: Pixels = px(12.);
/// The language tag a focused code block shows in its panel's top-right
/// corner, flush with the panel's top and right edges: its height and its
/// horizontal padding. It is drawn over the block's own text, so it takes no
/// room from the layout and never reaches past the panel.
const CODE_LANGUAGE_HEIGHT: Pixels = px(18.);
const CODE_LANGUAGE_PADDING: Pixels = px(6.);
const CODE_RADIUS: Pixels = px(12.);
/// The space between a picture's spelled-out source and the picture drawn
/// under it while the caret is in the source.
const PREVIEW_GAP: Pixels = px(6.);
/// How far a picture sharing its line with text stands inside the row, above
/// and below: it is drawn as tall as the row allows and no taller.
const INLINE_IMAGE_INSET: Pixels = px(2.);

/// A table is a grid: the projection gives every cell a line of its own, and
/// the table pass puts the cells of one row on one band of y. A column is as
/// wide as its widest cell wants to be, never narrower than its own
/// min-content width, and the grid as a whole is content-sized rather than
/// stretched to the editor's width; a grid that still does not fit scrolls
/// sideways within the note.
const CELL_MIN_WIDTH: Pixels = px(56.);
/// How much of one unbreakable unit a column reserves room for. Past this a
/// very long word — a bare URL, a path — is left to wrap at whatever
/// opportunities the wrapper does find inside it rather than widening the grid
/// without bound.
const CELL_MAX_MIN_CONTENT: Pixels = px(240.);
const TABLE_LINE: Pixels = px(1.);
/// How wide the fade at a clipped edge of a scrolling grid is.
const TABLE_FADE: Pixels = px(14.);
/// How far under a scrolling grid its scrollbar reaches. The thumb stands in the gap
/// the grid keeps below itself, clear of the last row's text.
const TABLE_SCROLLBAR_ROOM: Pixels = px(10.);
/// A quote bar, drawn beside a line and beside a whole grid alike.
const QUOTE_BAR: Pixels = px(2.);

/// The byte index of the `n`th `char` of `text`, clamped to its length.
fn char_to_byte(text: &str, n: usize) -> usize {
    text.char_indices().nth(n).map_or(text.len(), |(i, _)| i)
}

/// The number of `char`s before byte index `byte`.
fn byte_to_char(text: &str, byte: usize) -> usize {
    text[..byte.min(text.len())].chars().count()
}

/// What one paint produced, handed to the view as a value once prepaint is
/// done: the laid-out rows, where each grid stands, the box the content was
/// drawn in and the single-line field's sideways scroll.
///
/// The frame describes the last paint. After an edit it is a frame behind the
/// projection until the next prepaint replaces it, so a reader that maps a
/// position through it right after an edit may miss; hit testing and the
/// caret's geometry are asked between paints, when the two agree.
#[derive(Default)]
pub(crate) struct FrameLayout {
    rows: Vec<LayoutLine>,
    /// How far each grid that does not fit the note is scrolled sideways, keyed
    /// by the position before its table node. Kept across frames — it is the
    /// reader's place in the grid — and dropped when the grid is gone.
    tables: HashMap<usize, TableScroll>,
    /// The box the last frame drew the note's content in, which is what a grid
    /// is clipped to and what the table toolbar anchors inside.
    content_bounds: Bounds<Pixels>,
    single_line_scroll_x: Pixels,
    /// Where the last paint put the top of the document, in the window, and
    /// the scroll offset it was put there under. A later frame predicts what
    /// the viewport shows from these and how far the scroll has moved since.
    placed: Option<(Pixels, Pixels)>,
}

/// The lines a frame draws. A rendered verbatim line is drawn as its page: the
/// page's lines, placed under the line's origin, stand in for its source rows,
/// or follow them while the caret is in the source. They picture the source,
/// so each says it is inert: no caret, selection or composition is drawn on it.
fn painted_lines(rows: &[LayoutLine]) -> Vec<(std::borrow::Cow<'_, LayoutLine>, bool)> {
    rows.iter()
        .flat_map(|row| match &row.rendered {
            Some(page) => page
                .under_source()
                .then_some((std::borrow::Cow::Borrowed(row), false))
                .into_iter()
                .chain(page.lines.iter().map(|(at, line)| {
                    let mut line = line.clone();
                    line.origin = row.origin + *at + point(px(0.), page.top);
                    (std::borrow::Cow::Owned(line), true)
                }))
                .collect::<Vec<_>>(),
            None => vec![(std::borrow::Cow::Borrowed(row), false)],
        })
        .collect()
}

impl FrameLayout {
    /// The picture the last frame drew under `point`.
    pub(crate) fn picture_at(
        &self,
        point: Point<Pixels>,
    ) -> Option<Arc<crate::animation::Picture>> {
        painted_lines(&self.rows).iter().find_map(|(line, _)| {
            line.pictures()
                .find(|(bounds, _)| bounds.contains(&point))
                .map(|(_, picture)| picture.clone())
        })
    }

    /// Where the last paint put the top of the document, and the scroll offset
    /// it did so under. `None` before the first paint.
    pub(crate) fn placed(&self) -> Option<(Pixels, Pixels)> {
        self.placed
    }

    /// Take the rows a key laid out between two paints, placed as the last
    /// paint would have placed them.
    pub(crate) fn replace_rows(&mut self, mut rows: Vec<LayoutLine>) {
        shift_sideways(&mut rows, &self.tables, self.single_line_scroll_x);
        self.rows = rows;
    }

    /// The laid-out rows, in document order.
    pub(crate) fn rows(&self) -> &[LayoutLine] {
        &self.rows
    }

    /// Where each overflowing grid stands.
    pub(crate) fn tables(&self) -> &HashMap<usize, TableScroll> {
        &self.tables
    }

    /// The grids' places, for a wheel event that moves one.
    pub(crate) fn tables_mut(&mut self) -> &mut HashMap<usize, TableScroll> {
        &mut self.tables
    }

    /// The box the content was drawn in.
    pub(crate) fn content_bounds(&self) -> Bounds<Pixels> {
        self.content_bounds
    }

    /// How far the single-line field is scrolled sideways.
    pub(crate) fn single_line_scroll_x(&self) -> Pixels {
        self.single_line_scroll_x
    }

    /// Give back the rows of an editor that is not being drawn. The grids'
    /// places stay: they are the reader's, and the next paint keeps them.
    pub(crate) fn release_rows(&mut self) {
        self.rows = Vec::new();
    }

    /// Forget the rows and the grids' places when the document is replaced;
    /// the content box stays what the last paint made it.
    pub(crate) fn clear(&mut self) {
        self.rows.clear();
        self.tables.clear();
        self.single_line_scroll_x = px(0.);
    }
}

pub(crate) struct EditorSurface {
    pub editor: Entity<EditorView>,
}

pub(crate) struct SurfacePrepaint {
    rows: Vec<LayoutLine>,
    task_hitboxes: Vec<Hitbox>,
    /// The part of each scrolling grid the reader can see.
    strips: Vec<(usize, Bounds<Pixels>)>,
    table_scrollbars: Vec<AnyElement>,
    placed: Vec<crate::PlacedLine>,
    widgets: Vec<AnyElement>,
}
impl Element for EditorSurface {
    type RequestLayoutState = ();
    type PrepaintState = SurfacePrepaint;
    fn id(&self) -> Option<ElementId> {
        None
    }
    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }
    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        _: &mut App,
    ) -> (LayoutId, ()) {
        let editor = self.editor.clone();
        let mut style = Style::default();
        style.size.width = relative(1.).into();
        style.flex_shrink = 0.;
        (
            window.request_measured_layout(style, move |known, available, window, cx| {
                editor.update(cx, |editor, _| {
                    editor.shaping.set_scale_factor(window.scale_factor());
                });
                let view = editor.read(cx);
                let width = known.width.unwrap_or(match available.width {
                    AvailableSpace::Definite(w) => w,
                    _ if view.single_line => px(0.),
                    _ => px(600.),
                });
                let column = column_width(width, view.style().max_line_width);
                let (height, unmeasured) = view.lay_out(column, None, true, window);
                view.unmeasured.set(unmeasured);
                let base = if view.single_line {
                    px(0.)
                } else {
                    view.style().trailing
                };
                size(width, base + height)
            }),
            (),
        )
    }
    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) -> SurfacePrepaint {
        let view = self.editor.read(cx);
        // The element spans the view; the text is laid out in the column
        // inside it, and every row is placed there. Hit testing, the caret,
        // the selection and every popup read the rows, so they follow.
        let bounds = column_bounds(bounds, view.style().max_line_width);
        // Where the viewport stands is known now rather than predicted, so
        // whatever of it the measuring pass did not lay out is laid out here.
        let viewport = view.scroll.bounds();
        let visible = (viewport.size.height > px(0.)).then(|| {
            let start = (viewport.top() - bounds.top()).max(px(0.));
            start..start + viewport.size.height
        });
        view.lay_out(bounds.size.width, visible, false, window);
        let mut rows = view.placed_lines(bounds);
        // Lines not yet shaped are only estimates; a few more are measured
        // every frame until none is left, so the note's length settles without
        // any one frame paying for all of it.
        if view.unmeasured.get() {
            window.request_animation_frame();
        }
        let head = view.head();
        let single_line_scroll_x = if view.single_line {
            rows.first()
                .map(|row| {
                    let offset = row.pos_to_offset(head);
                    crate::single_line::scroll_offset(
                        view.frame.single_line_scroll_x(),
                        row.caret(offset, view.caret.upstream()).x - bounds.left(),
                        row.rows
                            .first()
                            .map(|inner| inner.line.size(row.line_height).width)
                            .unwrap_or(px(0.)),
                        bounds.size.width,
                    )
                })
                .unwrap_or(px(0.))
        } else {
            px(0.)
        };
        // Where each grid stands before it is moved: a grid that does not fit
        // keeps whatever the reader scrolled it to, clamped to what is left of
        // it. A grid this frame draws that fits loses its entry, and so does
        // one the document no longer holds; one only scrolled out of view
        // keeps it.
        let overflows = table_overflows(&rows, bounds);
        let mut scroll = view.frame.tables().clone();
        if !scroll.is_empty() {
            let drawn: std::collections::HashSet<usize> = rows
                .iter()
                .filter_map(|row| Some(row.table?.table))
                .collect();
            let held: std::collections::HashSet<usize> = view
                .projection()
                .lines()
                .iter()
                .filter_map(|line| Some(view.types.table_cell_of(line)?.0))
                .collect();
            scroll.retain(|table, _| {
                overflows.contains_key(table) || (!drawn.contains(table) && held.contains(table))
            });
        }
        for (table, overflow) in &overflows {
            let entry = scroll.entry(*table).or_default();
            entry.overflow = *overflow;
            entry.offset = entry.offset.clamp(px(0.), *overflow);
        }
        // The caret's own cell is brought into the visible strip, as the
        // vertical reveal below brings its line into the viewport. Nothing is
        // animated either way, so reduced motion has nothing to turn off.
        if view.caret.reveal_pending()
            && !view.single_line
            && let Some((cell, box_)) = rows
                .iter()
                .find(|row| row.contains(head))
                .and_then(|row| Some((row.table?, row.cell_bounds()?)))
            && let Some(grid) = scroll.get_mut(&cell.table)
        {
            grid.offset = reveal_offset(box_, bounds, grid.offset, grid.overflow);
        }
        // Every consumer uses these translated rows: paint, hit testing,
        // selection, input-method rectangles, and accessible text bounds.
        shift_sideways(&mut rows, &scroll, single_line_scroll_x);
        let strips = visible_strips(&rows, &scroll, bounds);
        if window.is_a11y_active() {
            let mut lines = view.shaping().lines();
            let place = |index: usize| {
                let top = lines.top(index);
                let height = lines.top(index + 1) - top;
                Bounds::new(
                    point(bounds.left(), bounds.top() + top),
                    size(bounds.size.width, height),
                )
            };
            // `place` needs the lines mutably, to settle where each starts, and
            // is only ever called one line at a time.
            let place = std::cell::RefCell::new(place);
            view.accessible_text.borrow_mut().update(
                view.projection_arc(),
                view.state(),
                &view.types,
                &rows,
                &|index| (place.borrow_mut())(index),
                crate::accessibility::Space::new(bounds.top(), window.scale_factor()),
            );
        }
        let revealed = self.editor.update(cx, |editor, cx| {
            editor.render_math(cx);
            if editor.shaping().images().has_requests() {
                editor.fetch_remote_images(cx);
            }
            let scroll_y = editor.scroll.offset().y;
            editor.set_frame(FrameLayout {
                rows: rows.clone(),
                tables: scroll,
                content_bounds: bounds,
                single_line_scroll_x,
                placed: Some((bounds.top(), scroll_y)),
            });
            if editor.caret.take_reveal() {
                if editor.single_line {
                    return false;
                }
                let head = editor.head();
                if let Some((row, offset)) = rows.iter().find(|row| row.contains(head)).map(|row| {
                    let offset = row.pos_to_offset(head);
                    (row, offset)
                }) {
                    let caret = row.caret(offset, editor.caret.upstream());
                    let viewport = editor.scroll.bounds();
                    let margin = px(12.);
                    let top = viewport.top() + editor.style().top_overlay;
                    let bottom = viewport.bottom() - editor.style().bottom_overlay;
                    let correction = if caret.y < top + margin {
                        top + margin - caret.y
                    } else if caret.y + row.line_height > bottom - margin {
                        bottom - margin - caret.y - row.line_height
                    } else {
                        px(0.)
                    };
                    if correction != px(0.) {
                        let offset = editor.scroll.offset();
                        editor
                            .scroll
                            .set_offset(point(offset.x, offset.y + correction));
                        return true;
                    }
                }
            }
            false
        });
        // The scroll container placed this frame before the caret was found
        // out of view, so the move shows in the next one. A notify here, in
        // the middle of drawing, would not ask for it.
        if revealed {
            window.request_animation_frame();
        }
        // Cursor regions share the checkbox geometry used by click handling.
        // Normal hitboxes preserve the editor's mouse handlers and obey clipping
        // and occlusion by controls drawn above the editor.
        let task_hitboxes = rows
            .iter()
            .filter_map(|row| row.task_marker())
            .map(|(_, bounds)| window.insert_hitbox(bounds, HitboxBehavior::Normal))
            .collect();
        let table_scrollbars = table_scrollbars(&self.editor, &strips, window, cx);
        let presenter = self.editor.read(cx).presenter();
        let placed = if presenter.is_some() {
            crate::present::placed(&rows, bounds)
        } else {
            Vec::new()
        };
        let widgets = presenter
            .map(|presenter| presenter.widgets(&placed, bounds, &self.editor, window, cx))
            .unwrap_or_default()
            .into_iter()
            .map(|widget| {
                let mut element = widget.element;
                element.prepaint_as_root(
                    widget.bounds.origin,
                    widget.bounds.size.map(AvailableSpace::Definite),
                    window,
                    cx,
                );
                element
            })
            .collect();
        SurfacePrepaint {
            rows,
            task_hitboxes,
            strips,
            table_scrollbars,
            placed,
            widgets,
        }
    }
    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _: &mut (),
        prepaint: &mut SurfacePrepaint,
        window: &mut Window,
        cx: &mut App,
    ) {
        for hitbox in &prepaint.task_hitboxes {
            window.set_cursor_style(CursorStyle::PointingHand, hitbox);
        }
        let rows = &mut prepaint.rows;
        let editor = self.editor.read(cx);
        if window.is_a11y_active() {
            editor
                .accessible_text
                .borrow()
                .bind_controls(&self.editor, window);
        }
        let presenter = editor.presenter();
        let read_only = editor.read_only();
        let projection = editor.projection();
        let state = editor.state();
        let doc = state.doc();
        let selection = state.selection();
        let (a, b) = (selection.from(doc), selection.to(doc));
        let caret_pos = selection.head(doc);
        // Other find hits. The current one is the selection, painted below.
        let find_hits: Vec<(usize, usize)> = markraft_core::decorations::collect_decorations(state)
            .all()
            .into_iter()
            .filter(|decoration| decoration.spec().attrs.get(crate::find::ROLE).is_some())
            .filter_map(|decoration| decoration.range())
            .collect();
        let text_diagnostics = editor.text_diagnostics.clone();
        let marked = markraft_core::composition::composition_range(state)
            .map(|range| (range.from, range.to));
        let focused = editor.focus.is_focused(window);
        let caret_visible = editor.caret_blink.visible && window.is_window_active();
        let caret_shape = editor.extension_caret();
        let handoff = editor.caret_blink.handoff();
        // The bar this frame would draw, whole and unclipped, for a native
        // layer to blink once the caret is idle.
        let mut idle_bar = None;
        // The grapheme the caret rests on, for the shapes that cover one.
        // The row that draws the caret keeps this only while it stays inside it.
        let caret_next = (caret_shape != CaretShape::Bar && a == b)
            .then(|| projection.next_grapheme_boundary(caret_pos))
            .flatten();
        let focus = editor.focus.clone();
        let upstream = editor.caret.upstream();
        let style = editor.style().clone();
        let scroll = editor.frame.tables().clone();
        let placeholder = (projection.line_count() == 1 && projection.plain_text().is_empty())
            .then(|| {
                let heading = editor.types.heading_level(&projection.lines()[0]);
                (editor.placeholder.clone(), heading)
            });
        let shown = editor.player.shown();
        let rehover = editor.rehover.take();
        for frame in editor.player.take_retired() {
            let _ = window.drop_image(frame);
        }
        let mut shown_painted = false;
        window.handle_input(
            &focus,
            ElementInputHandler::new(bounds, self.editor.clone()),
            cx,
        );
        // The text's own column, where prepaint placed the rows.
        let bounds = column_bounds(bounds, style.max_line_width);
        // A grid wider than the note is drawn scrolled, so the painting below is
        // held inside the editor's own content box. Nothing else ever draws
        // outside it, and the mask only goes up where a grid needs it.
        let strips = std::mem::take(&mut prepaint.strips);
        route_table_wheel(&self.editor, &strips, window);
        let mask = (!strips.is_empty()).then_some(ContentMask { bounds });
        window.with_content_mask(mask, |window| {
            // The grids first: their bands and lines sit under everything a cell
            // draws, including the selection.
            match &presenter {
                Some(presenter) => {
                    for quad in presenter.underlay(&prepaint.placed, bounds, window) {
                        window.paint_quad(quad);
                    }
                }
                None => paint_tables(rows, &style, caret_pos, &scroll, window),
            }
            let painted = painted_lines(rows);
            for (row, inert) in &painted {
                let (row, inert): (&LayoutLine, bool) = (row, *inert);
                paint_labels(row, bounds.left(), window, cx);
                if row.replaced.is_some() {
                    continue;
                }
                paint_fills(row, window);
                paint_formulas(row, window, cx);
                for atom in &row.atoms {
                    paint_atom(row, atom, &style, window, cx);
                }
                shown_painted |= paint_pictures(row, &shown, &style, window);
                match row.decoration {
                    Some(Decoration::Quote {
                        levels,
                        joined,
                        tones,
                    }) => {
                        // A callout's header sits above the block, so the bars
                        // beside it reach up over it: its own, and those of the
                        // quotes around it, which would otherwise break there.
                        let lift = row
                            .callout_header
                            .as_ref()
                            .map_or(px(0.), |_| CALLOUT_HEADER_HEIGHT);
                        for level in 0..levels {
                            let height = if level < joined {
                                row.height
                            } else {
                                row.text_height()
                            };
                            let (top, height) = (row.origin.y - lift, height + lift);
                            let bar_x = row.quote_bar_x(levels, level, &style);
                            window.paint_quad(fill(
                                Bounds::new(point(bar_x, top), size(QUOTE_BAR, height)),
                                quote_bar_color(&tones, level, &style),
                            ));
                        }
                    }
                    Some(Decoration::Divider) => window.paint_quad(fill(
                        Bounds::new(
                            point(row.origin.x, row.origin.y + row.line_height * 0.5),
                            size(row.width, px(1.5)),
                        ),
                        style.rule,
                    )),
                    Some(Decoration::Code {
                        levels,
                        joined,
                        tones,
                    }) => {
                        // The panel stands where a paragraph's text would in
                        // the same quotes, so the bars keep their places; they
                        // reach over the panel's padding.
                        let top = row.origin.y - row.top_gap;
                        for level in 0..levels {
                            let below = if level < joined {
                                row.height
                            } else {
                                row.text_height() + row.code_panel_room()
                            };
                            let bar_x = row.quote_bar_x(levels, level, &style);
                            window.paint_quad(fill(
                                Bounds::new(
                                    point(bar_x, top),
                                    size(QUOTE_BAR, row.top_gap + below),
                                ),
                                quote_bar_color(&tones, level, &style),
                            ));
                        }
                        window.paint_quad(
                            fill(
                                Bounds::new(
                                    point(
                                        row.origin.x - CODE_PADDING,
                                        row.origin.y - row.code_panel_room(),
                                    ),
                                    size(
                                        row.width + CODE_PADDING * 2.,
                                        row.text_height() + row.code_panel_room() * 2.,
                                    ),
                                ),
                                style.code_background,
                            )
                            .corner_radii(Corners::all(CODE_RADIUS)),
                        );
                    }
                    None => {}
                }
                if let Some(header) = &row.callout_header {
                    let _ = header.label.paint(
                        row.callout_header_origin(),
                        CALLOUT_HEADER_HEIGHT,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
                // A run's own fill (a `==highlight==`) is not drawn by the line's
                // `paint`, which only lays down glyphs and their decorations. It
                // goes down here, over the block's chrome and under the
                // selection, so a selected highlight still reads as selected.
                for inner in &row.rows {
                    if inner.paint_rows.is_empty() {
                        let origin =
                            row.origin + point(px(0.), row.visual_text_top(inner.visual_start));
                        let _ = inner.line.paint_background(
                            origin,
                            row.line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    } else {
                        for (index, line) in inner.paint_rows.iter().enumerate() {
                            let visual = inner.visual_start + index;
                            let origin = row.origin
                                + point(row.row_shift(visual), row.visual_text_top(visual));
                            let _ = line.paint_background(
                                origin,
                                row.line_height,
                                TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        }
                    }
                }
                // Inline code pills go over the fill: a code span inside a
                // highlight carries the fill across its whole slot, so the band
                // runs unbroken through it and the pill sits on top.
                for inner in &row.rows {
                    for code in inner.inline_code.iter().filter(|code| !code.raised) {
                        // A pill shorter than the line.
                        let inset = (row.line_height * 0.1).round();
                        let pill = Bounds::new(
                            row.origin
                                + point(
                                    code.left + row.row_shift(code.visual_row),
                                    row.visual_text_top(code.visual_row) + inset,
                                ),
                            size(code.slot, row.line_height - inset * 2.),
                        );
                        window.paint_quad(
                            fill(pill, style.inline_code_background)
                                .corner_radii(style.code_radius),
                        );
                    }
                }
                // Under the selection, over the block's own fills: a selected
                // hit still reads as selected, and the rest stay visible beside it.
                if !inert {
                    for &(from_doc, to_doc) in &find_hits {
                        if to_doc <= row.from || from_doc > row.to() {
                            continue;
                        }
                        let from = row.pos_to_offset(from_doc);
                        let to = row.pos_to_offset(to_doc);
                        let spans_next = to_doc > row.to();
                        for rect in row.rectangles(from..to.min(row.char_len), spans_next) {
                            window.paint_quad(fill(rect, style.find));
                        }
                    }
                }
                if a != b && !inert {
                    let from = row.pos_to_offset(a);
                    let to = row.pos_to_offset(b);
                    if b > row.from && a <= row.to() {
                        let spans_next = b > row.to();
                        let selection = if focused {
                            style.selection
                        } else {
                            style.selection_inactive
                        };
                        if matches!(row.decoration, Some(Decoration::Divider)) {
                            // A divider has no text to cover: a selection over it
                            // covers the whole rule, or a selected divider would
                            // show as the stub a selection leaves past a line end.
                            window.paint_quad(fill(
                                Bounds::new(row.origin, size(row.width, row.line_height)),
                                selection,
                            ));
                        } else {
                            for rect in row.rectangles(from..to.min(row.char_len), spans_next) {
                                window.paint_quad(fill(rect, selection));
                            }
                        }
                    }
                }
                for inner in &row.rows {
                    if inner.paint_rows.is_empty() {
                        let origin =
                            row.origin + point(px(0.), row.visual_text_top(inner.visual_start));
                        let (align, width) = match row.align {
                            Align::Start => (TextAlign::Left, None),
                            Align::Center => (TextAlign::Center, Some(row.width)),
                            Align::End => (TextAlign::Right, Some(row.width)),
                        };
                        let _ = inner.line.paint(
                            origin,
                            row.line_height,
                            align,
                            width.map(|width| Bounds::new(origin, size(width, row.line_height))),
                            window,
                            cx,
                        );
                    } else {
                        for (index, line) in inner.paint_rows.iter().enumerate() {
                            let visual = inner.visual_start + index;
                            let origin = row.origin
                                + point(row.row_shift(visual), row.visual_text_top(visual));
                            let _ = line.paint(
                                origin,
                                row.line_height,
                                TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        }
                    }
                    for code in &inner.inline_code {
                        let _ = code.line.paint(
                            row.origin
                                + point(
                                    code.text_left() + row.row_shift(code.visual_row),
                                    row.visual_text_top(code.visual_row) - code.lift,
                                ),
                            row.line_height,
                            TextAlign::Left,
                            None,
                            window,
                            cx,
                        );
                    }
                }
                if let Some(marker) = &row.marker {
                    paint_marker(row, marker, &style, window, cx);
                }
                if !inert && row.code_pos.is_none() {
                    for diagnostic in &text_diagnostics {
                        if diagnostic.end <= row.from || diagnostic.start >= row.to() {
                            continue;
                        }
                        let from = row.pos_to_offset(diagnostic.start.max(row.from));
                        let to = row.pos_to_offset(diagnostic.end.min(row.to()));
                        for rect in row.rectangles(from..to.min(row.char_len), false) {
                            window.paint_underline(
                                point(rect.left(), rect.bottom() - px(2.)),
                                rect.size.width,
                                &UnderlineStyle {
                                    thickness: px(1.),
                                    color: Some(rgb(0xd93025).into()),
                                    wavy: true,
                                },
                            );
                        }
                    }
                }
                if row.index == 0
                    && !inert
                    && let Some((text, heading)) =
                        placeholder.as_ref().filter(|(text, _)| !text.is_empty())
                {
                    // Presentation only: the empty block still owns hit testing and IME coordinates.
                    // Match the block the placeholder sits in — a heading's size and weight —
                    // so the hint tracks the caret rather than staying body-sized.
                    let (font_size, face) = placeholder_face(*heading, &style);
                    let run = TextRun {
                        len: text.len(),
                        font: face,
                        color: style.muted_text,
                        background_color: None,
                        underline: None,
                        strikethrough: None,
                    };
                    if let Ok(lines) = window.text_system().shape_text(
                        text.clone(),
                        font_size,
                        &[run],
                        Some(row.width),
                        Some(1),
                    ) {
                        for line in lines {
                            let _ = line.paint(
                                row.origin,
                                row.line_height,
                                TextAlign::Left,
                                None,
                                window,
                                cx,
                            );
                        }
                    }
                }
                if let Some((start, end)) = marked
                    && !inert
                    && end > row.from
                    && start <= row.to()
                {
                    let from = row.pos_to_offset(start);
                    let to = row.pos_to_offset(end);
                    for mut rect in row.rectangles(from..to, false) {
                        rect.origin.y += rect.size.height - px(2.);
                        rect.size.height = px(1.5);
                        window.paint_quad(fill(rect, style.caret));
                    }
                }
                if focused && !read_only && a == b && !inert && row.contains(caret_pos) {
                    let mut color = style.caret;
                    if caret_shape == CaretShape::Block {
                        color.a = BLOCK_CARET_ALPHA;
                    }
                    let quad = caret_quad(
                        row,
                        row.pos_to_offset(caret_pos),
                        caret_next
                            .filter(|next| row.contains(*next))
                            .map(|next| row.pos_to_offset(next)),
                        upstream,
                        caret_shape,
                    );
                    if caret_visible {
                        window.paint_quad(fill(quad, color));
                    } else if handoff == caret::Handoff::Pending
                        && caret_shape == CaretShape::Bar
                        && window.content_mask().bounds.intersect(&quad) == quad
                    {
                        idle_bar = Some((quad, color));
                    }
                }
            }
            // A focused code block's language tag sits in its panel's corner,
            // over the block's own text, so it goes down after every line.
            for row in rows.iter() {
                if let (Some(label), Some(bounds)) =
                    (&row.code_language, row.code_language_bounds())
                {
                    // A shade darker than the panel it sits on, and cut to its
                    // corner: rounded where the panel is, and on the one
                    // corner that stands inside it.
                    let mut tone = style.code_background;
                    tone.l = (tone.l - 0.04).max(0.);
                    window.paint_quad(fill(bounds, tone).corner_radii(Corners {
                        top_left: px(0.),
                        top_right: CODE_RADIUS,
                        bottom_right: px(0.),
                        bottom_left: px(6.),
                    }));
                    let _ = label.paint(
                        point(
                            bounds.left() + CODE_LANGUAGE_PADDING,
                            bounds.top() + (CODE_LANGUAGE_HEIGHT - row.line_height) * 0.5,
                        ),
                        row.line_height,
                        TextAlign::Left,
                        None,
                        window,
                        cx,
                    );
                }
            }
            // Last, over the cells: the fade is what says a clipped grid continues.
            for (table, strip) in &strips {
                if let Some(grid) = scroll.get(table) {
                    paint_table_fades(*strip, *grid, &style, window);
                }
            }
        });
        for scrollbar in &mut prepaint.table_scrollbars {
            scrollbar.paint(window, cx);
        }
        for widget in &mut prepaint.widgets {
            widget.paint(window, cx);
        }
        match handoff {
            caret::Handoff::None => {}
            caret::Handoff::Pending => self
                .editor
                .update(cx, |editor, cx| editor.hand_off_caret(idle_bar, window, cx)),
            caret::Handoff::Shown => self
                .editor
                .update(cx, |editor, cx| editor.take_back_caret(cx)),
        }
        // The picture playing has scrolled away or left the document: it
        // stops rather than repaint what no one sees.
        if rehover {
            // This frame's layout is the scrolled one the pointer now rests on.
            self.editor.update(cx, |editor, cx| {
                let pointer = editor.pointer;
                editor.hover_picture(pointer, cx);
            });
        } else if shown.any() && !shown_painted {
            self.editor
                .update(cx, |editor, cx| editor.hover_picture(None, cx));
        }
    }
}

/// Face and size for the empty-document placeholder, matching the block it sits in.
pub(super) fn placeholder_face(heading: Option<u8>, style: &EditorStyle) -> (Pixels, Font) {
    let mut face = font(style.font_family.clone());
    if heading.is_some() {
        face.weight = FontWeight::BOLD;
    }
    (style.font_size(heading, false), face)
}

/// Move each row by how far its sideways scroll has taken it: the single-line
/// field's, and a scrolled grid's for its cells.
fn shift_sideways(
    rows: &mut [LayoutLine],
    tables: &HashMap<usize, TableScroll>,
    single_line_scroll_x: Pixels,
) {
    for row in rows {
        row.origin.x -= single_line_scroll_x;
        if let Some(cell) = row.table
            && let Some(entry) = tables.get(&cell.table)
        {
            row.origin.x -= entry.offset;
        }
    }
}

/// Send a horizontal wheel over a scrolling grid to that grid.
///
/// The note's own scroller reads a purely horizontal delta as a vertical one, so
/// an event a grid takes has to be stopped before it bubbles there. An event
/// that also carries a vertical component keeps going, and still scrolls the
/// note.
fn route_table_wheel(
    editor: &Entity<EditorView>,
    strips: &[(usize, Bounds<Pixels>)],
    window: &mut Window,
) {
    if strips.is_empty() {
        return;
    }
    let strips = strips.to_vec();
    let editor = editor.clone();
    let line_height = window.line_height();
    window.on_mouse_event(move |event: &ScrollEvent, phase, _, cx| {
        let delta = event.delta.pixel_delta(line_height);
        // Only a gesture that is mostly sideways; the stray x of a vertical
        // swipe would otherwise drag the grid along with the note.
        if phase != DispatchPhase::Capture || delta.x.abs() <= delta.y.abs() {
            return;
        }
        let Some((table, _)) = strips
            .iter()
            .find(|(_, bounds)| bounds.contains(&event.position))
        else {
            return;
        };
        editor.update(cx, |editor, cx| {
            if let Some(grid) = editor.frame.tables().get(table) {
                editor.scroll_table(*table, grid.offset - delta.x, cx);
            }
        });
        if delta.y == px(0.) {
            cx.stop_propagation();
        }
    });
}

/// The scrollbar under each scrolling grid, placed where this frame draws the grid.
///
/// A grid is not a scroller of its own: the editor moves its cells. So its scrollbar is
/// made here, once the grid's place is known, and drawn by the surface.
fn table_scrollbars(
    editor: &Entity<EditorView>,
    strips: &[(usize, Bounds<Pixels>)],
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    if strips.is_empty() {
        return Vec::new();
    }
    let view = editor.read(cx);
    let color = view.style().scrollbar;
    let grids: Vec<_> = strips
        .iter()
        .filter_map(|(table, strip)| Some((*table, *strip, *view.frame.tables().get(table)?)))
        .collect();
    grids
        .into_iter()
        .map(|(table, mut strip, grid)| {
            strip.size.height += TABLE_SCROLLBAR_ROOM;
            let (scrolled, held) = (editor.clone(), editor.clone());
            let mut scrollbar = Scrollbar::sideways(
                ("table-scrollbar", table),
                strip,
                grid.offset,
                grid.overflow,
                color,
                move |offset, _, cx| {
                    scrolled.update(cx, |editor, cx| editor.scroll_table(table, offset, cx))
                },
            )
            .on_hold(move |is_held, _, cx| {
                held.update(cx, |editor, cx| editor.hold_scrollbar(*is_held, cx))
            })
            .into_any_element();
            scrollbar.prepaint_as_root(Point::default(), AvailableSpace::min_size(), window, cx);
            scrollbar
        })
        .collect()
}

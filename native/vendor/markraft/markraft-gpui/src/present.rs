//! What a host adds to how a document is drawn.
//!
//! The surface shapes and paints text. A [`Presenter`] decides, line by line,
//! what room that text gets, which line is folded away, how runs of source are
//! coloured or replaced by a chip, and what is drawn behind and above it. A
//! surface with a presenter draws none of its own block decorations.

use crate::EditorView;
use crate::surface::LayoutLine;
use gpui::{
    AnyElement, App, Bounds, Entity, FontFeatures, FontWeight, Hsla, PaintQuad, Pixels,
    SharedString, Window, px,
};
use markraft_core::Node;
use markraft_core::commands::ColumnAlignment;
use markraft_core::kind::DocTypes;
use markraft_core::projection::{Line, Projection};
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

/// The document a presenter is asked about.
pub struct Scene<'a> {
    /// The document.
    pub doc: &'a Node,
    /// Its lines.
    pub projection: &'a Arc<Projection>,
    /// The roles its node types play.
    pub types: &'a DocTypes,
    /// The selection, as document positions. Past the document in a view that
    /// only reads.
    pub selection: Range<usize>,
}

/// How a run of a line's text is set apart from the editor's own styling.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TextLook {
    /// The font family.
    pub family: Option<SharedString>,
    /// The font size, for a whole line only.
    pub size: Option<Pixels>,
    /// The height of a row, for a whole line only.
    pub line_height: Option<Pixels>,
    /// The weight, before a strong mark makes it bold.
    pub weight: Option<FontWeight>,
    /// Whether it is set in italics, for a run only.
    pub italic: bool,
    /// The text color.
    pub color: Option<Hsla>,
    /// The color of a line struck through the text.
    pub strike: Option<Hsla>,
}

/// Text drawn beside or above a line, which the document does not hold.
#[derive(Clone, Debug, PartialEq)]
pub struct Label {
    /// What it says.
    pub text: SharedString,
    /// Its font family.
    pub family: SharedString,
    /// Its font size.
    pub size: Pixels,
    /// Its weight.
    pub weight: FontWeight,
    /// Its font features.
    pub features: FontFeatures,
    /// Its color.
    pub color: Hsla,
    /// Where it starts, or ends when `ends` is set, from the column's left.
    pub x: Pixels,
    /// Whether `x` is where the label ends.
    pub ends: bool,
    /// Its distance from the top of the line's box and the height of its row,
    /// or `None` to share the baseline of the line's first row.
    pub row: Option<(Pixels, Pixels)>,
}

/// How one line is laid out.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineLook {
    /// Folded away: it takes no room and is not drawn.
    pub hidden: bool,
    /// Where its text starts, from the column's left.
    pub indent: Pixels,
    /// The room its text leaves at the column's right.
    pub inset_right: Pixels,
    /// The room above its text.
    pub above: Pixels,
    /// The room below its text.
    pub below: Pixels,
    /// How the whole line is set.
    pub text: TextLook,
    /// Draw nothing of the text, and give the line this height instead.
    pub replaced: Option<Pixels>,
    /// How opaque the line is, `None` for fully.
    pub opacity: Option<f32>,
    /// Characters drawn fainter than the rest, and how opaque they are.
    pub faded: Vec<(Range<usize>, f32)>,
    /// Labels around it.
    pub labels: Vec<Label>,
}

/// A run of source drawn as one unbreakable piece until the caret touches it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Chip {
    /// Words before its text, each with its own color and weight.
    pub lead: Vec<(SharedString, Hsla, FontWeight)>,
    /// What it says.
    pub text: SharedString,
    /// Its font family, `None` for the editor's.
    pub family: Option<SharedString>,
    /// Its font size, `None` for the line's.
    pub size: Option<Pixels>,
    /// Its weight.
    pub weight: Option<FontWeight>,
    /// Its text color.
    pub color: Option<Hsla>,
    /// The color of a line under its text.
    pub underline: Option<Hsla>,
    /// The asset path and color of an icon before the text.
    pub icon: Option<(SharedString, Hsla)>,
    /// The asset path and color of an icon after the text.
    pub suffix: Option<(SharedString, Hsla)>,
    /// The size of the icon before the text.
    pub icon_size: Pixels,
    /// The size of the icon after the text.
    pub suffix_size: Pixels,
    /// The gap between an icon and the text.
    pub gap: Pixels,
    /// The fill behind it.
    pub background: Option<Hsla>,
    /// The color of a border around it.
    pub border: Option<Hsla>,
    /// The radius of its corners.
    pub radius: Pixels,
    /// The room between its edge and what it holds.
    pub padding: Pixels,
    /// Its height, `None` for the row's.
    pub height: Option<Pixels>,
    /// How far it is lifted off the row's middle.
    pub lift: Pixels,
}

/// A fill behind a run of text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SpanFill {
    /// Its color.
    pub color: Hsla,
    /// The color of a hairline around it.
    pub edge: Option<Hsla>,
    /// The radius of its rounded ends.
    pub radius: Pixels,
    /// How far a rounded end reaches past the text.
    pub reach: Pixels,
    /// Whether its left end is rounded.
    pub starts: bool,
    /// Whether its right end is rounded.
    pub ends: bool,
    /// How much shorter than the row it is, above and below.
    pub inset: Pixels,
}

/// What becomes of a run of a line's text.
#[derive(Clone, Debug, PartialEq)]
pub enum SpanLook {
    /// It keeps its characters and takes these colors.
    Text {
        /// How the characters are set.
        text: TextLook,
        /// A fill behind them.
        fill: Option<SpanFill>,
        /// An underline.
        underline: Option<Hsla>,
    },
    /// It is drawn as a chip until the caret touches it.
    Chip(Box<Chip>),
    /// It is not drawn until the caret touches it.
    Hidden,
}

/// A run of a line's text and what becomes of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Span {
    /// Character offsets into the line's text.
    pub range: Range<usize>,
    /// What becomes of it.
    pub look: SpanLook,
}

/// A table cell a placed line is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedCell {
    /// The position before the table.
    pub table: usize,
    /// The cell's row, the header being row 0.
    pub row: usize,
    /// The cell's column.
    pub column: usize,
    /// How many rows the table has.
    pub rows: usize,
    /// How many columns the table has.
    pub columns: usize,
    /// How its column is aligned.
    pub alignment: ColumnAlignment,
    /// The whole cell, in window coordinates.
    pub bounds: Bounds<Pixels>,
}

/// A line as it was laid out, in window coordinates.
#[derive(Clone, Debug)]
pub struct PlacedLine {
    /// Its index in the projection.
    pub index: usize,
    /// The position its text starts at.
    pub from: usize,
    /// The position its text ends at.
    pub to: usize,
    /// Its text's box, without the room around it.
    pub text: Bounds<Pixels>,
    /// Its whole box: the column's width, from the room above to the room below.
    pub bounds: Bounds<Pixels>,
    /// The height of one row of text.
    pub line_height: Pixels,
    /// Where the first row of text starts.
    pub first_row: Pixels,
    /// The table cell it is.
    pub cell: Option<PlacedCell>,
    /// The pictures drawn in it, each with the document position of its image.
    pub pictures: Vec<(usize, Bounds<Pixels>)>,
}

/// An element drawn over the text.
pub struct Widget {
    /// Where it goes, in window coordinates.
    pub bounds: Bounds<Pixels>,
    /// The element, given exactly the bounds' size.
    pub element: AnyElement,
}

/// What a host adds to how a document is drawn.
pub trait Presenter {
    /// Changes whenever what a presenter says about unchanged text does.
    fn revision(&self) -> u64;

    /// Changes whenever a selection that moved within its lines changes what
    /// [`Presenter::line`] says about them. The lines keep their heights.
    fn emphasis(&self) -> u64 {
        0
    }

    /// Called before any line is asked about, whenever the document or the
    /// selection may have changed.
    fn sync(&self, scene: &Scene<'_>);

    /// How line `index` is laid out. Called for every line of the document, so
    /// it answers from what [`Presenter::sync`] worked out.
    fn line(&self, index: usize) -> LineLook;

    /// What becomes of the runs of a line about to be shaped, in order and
    /// without overlaps.
    fn spans(&self, index: usize, line: &Line, text: &str) -> Vec<Span>;

    /// How an atom is drawn, `None` for the editor's own way.
    fn atom(&self, node: &Node) -> Option<Chip>;

    /// The color of a tone in a code block, `None` for the editor's own.
    fn code_color(&self, tone: markraft_syntax::Tone) -> Option<Hsla>;

    /// What is painted behind the text of `lines`.
    fn underlay(
        &self,
        lines: &[PlacedLine],
        column: Bounds<Pixels>,
        window: &mut Window,
    ) -> Vec<PaintQuad>;

    /// The elements drawn over `lines`.
    fn widgets(
        &self,
        lines: &[PlacedLine],
        column: Bounds<Pixels>,
        editor: &Entity<EditorView>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Widget>;
}

/// A presenter shared between a host and its editor.
pub type SharedPresenter = Rc<dyn Presenter>;

pub(crate) fn placed(rows: &[LayoutLine], column: Bounds<Pixels>) -> Vec<PlacedLine> {
    rows.iter()
        .map(|row| {
            let top = row.origin.y - row.top_gap;
            PlacedLine {
                index: row.index,
                from: row.from,
                to: row.to(),
                text: Bounds::new(row.origin, gpui::size(row.width, row.shown_height())),
                bounds: Bounds::new(
                    gpui::point(column.left(), top),
                    gpui::size(column.size.width, (row.top_gap + row.height).max(px(0.))),
                ),
                line_height: row.line_height,
                first_row: row.origin.y + row.visual_text_top(0),
                cell: row.table.and_then(|cell| {
                    Some(PlacedCell {
                        table: cell.table,
                        row: cell.row,
                        column: cell.column,
                        rows: cell.rows,
                        columns: cell.columns,
                        alignment: cell.alignment,
                        bounds: row.cell_bounds()?,
                    })
                }),
                pictures: row
                    .placed_pictures()
                    .map(|(at, bounds, _)| (at, bounds))
                    .collect(),
            }
        })
        .collect()
}

fn named_color(
    colors: &[(SharedString, Hsla)],
    ty: Option<markraft_core::MarkTypeId>,
    marks: &markraft_core::MarkSet,
) -> Option<Hsla> {
    let mark = marks.iter().find(|mark| Some(mark.ty) == ty)?;
    let name = mark.attrs.get("color")?.as_str()?;
    colors
        .iter()
        .find(|(known, _)| known.as_ref() == name)
        .map(|(_, color)| *color)
}

pub(crate) fn mark_color(
    types: &DocTypes,
    marks: &markraft_core::MarkSet,
    style: &crate::EditorStyle,
) -> Option<Hsla> {
    named_color(&style.text_colors, types.text_color, marks)
}

pub(crate) fn highlight_color(
    types: &DocTypes,
    marks: &markraft_core::MarkSet,
    style: &crate::EditorStyle,
) -> Hsla {
    named_color(&style.highlight_colors, types.highlight, marks).unwrap_or(style.highlight)
}

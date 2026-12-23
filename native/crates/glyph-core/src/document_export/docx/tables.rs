use super::{
    super::{
        colors::Rgb,
        direction::direction_of,
        style::declaration,
        tree::{Element, Name, Tag},
        xml::xml,
    },
    blocks::align_of,
    flow::Flow,
    grid::{Grid, Slot},
    paragraph::Place,
};

const CELL_PADDING: i32 = 100;
const SMALL_COLUMNS: usize = 8;
const SMALL_TEXT: u32 = 13;
const SMALL_PADDING: i32 = 40;
const BORDER: &str = "D1D5DB";
const HEADER_FILL: Rgb = Rgb(0xf3_f4_f6);

fn cell_fill(cell: &Element) -> Option<Rgb> {
    let style = cell.get(Name::Style).unwrap_or_default();
    let fill = declaration(style, "background-color").or_else(|| declaration(style, "background"));
    fill.and_then(Rgb::parse)
        .or((cell.tag == Tag::Th).then_some(HEADER_FILL))
}

impl<'a> Flow<'_, 'a> {
    pub(super) fn table(&mut self, table: &'a Element, mut place: Place) {
        self.end_marker();
        place.style = None;
        place.bar = None;
        place.list_depth = 0;
        for caption in table.elements().filter(|part| part.tag == Tag::Caption) {
            self.children(caption, place.clone());
        }
        let grid = Grid::read(table);
        if grid.columns == 0 {
            return;
        }
        let is_dense = grid.columns > SMALL_COLUMNS;
        let padding = if is_dense {
            SMALL_PADDING
        } else {
            CELL_PADDING
        };
        let widths = grid.widths(place.width);
        self.open_table(
            &widths,
            &place,
            padding,
            direction_of(&table.children) == Some(true),
        );
        let mut marks = self.marks.inside(table);
        if is_dense {
            marks.half_points = Some(SMALL_TEXT);
        }
        let outer = std::mem::replace(&mut self.marks, marks);
        let mut leads = true;
        for row in &grid.rows {
            self.story.xml.push_str("<w:tr><w:trPr><w:cantSplit/>");
            leads &= row.is_header;
            if leads {
                self.story.xml.push_str("<w:tblHeader/>");
            }
            self.story.xml.push_str("</w:trPr>");
            let mut at = 0;
            for slot in &row.slots {
                let width = widths[at..at + slot.span()].iter().sum();
                self.slot(slot, width, padding);
                at += slot.span();
            }
            self.story.xml.push_str("</w:tr>");
        }
        self.marks = outer;
        self.story.xml.push_str("</w:tbl>");
        self.add_gap();
    }

    fn open_table(&mut self, widths: &[i32], place: &Place, padding: i32, is_rtl: bool) {
        let out = &mut self.story.xml;
        out.push_str("<w:tbl><w:tblPr>");
        if is_rtl {
            out.push_str("<w:bidiVisual/>");
        }
        xml!(
            out,
            "<w:tblW w:w=\"{}\" w:type=\"dxa\"/>",
            widths.iter().sum::<i32>()
        );
        xml!(
            out,
            "<w:tblInd w:w=\"{}\" w:type=\"dxa\"/><w:tblBorders>",
            place.left
        );
        for side in ["top", "left", "bottom", "right", "insideH", "insideV"] {
            xml!(
                out,
                "<w:{side} w:val=\"single\" w:sz=\"4\" w:space=\"0\" w:color=\"{BORDER}\"/>"
            );
        }
        out.push_str("</w:tblBorders><w:tblLayout w:type=\"fixed\"/><w:tblCellMar>");
        for (side, width) in [
            ("top", 60),
            ("left", padding),
            ("bottom", 60),
            ("right", padding),
        ] {
            xml!(out, "<w:{side} w:w=\"{width}\" w:type=\"dxa\"/>");
        }
        out.push_str("</w:tblCellMar></w:tblPr><w:tblGrid>");
        for width in widths {
            xml!(out, "<w:gridCol w:w=\"{width}\"/>");
        }
        out.push_str("</w:tblGrid>");
    }

    fn slot(&mut self, slot: &Slot<'a>, width: i32, padding: i32) {
        let out = &mut self.story.xml;
        xml!(out, "<w:tc><w:tcPr><w:tcW w:w=\"{width}\" w:type=\"dxa\"/>");
        if slot.span() > 1 {
            xml!(out, "<w:gridSpan w:val=\"{}\"/>", slot.span());
        }
        let Slot::Cell {
            cells, starts_rows, ..
        } = slot
        else {
            if matches!(slot, Slot::Covered { .. }) {
                out.push_str("<w:vMerge/>");
            }
            return out.push_str("</w:tcPr><w:p/></w:tc>");
        };
        if *starts_rows {
            out.push_str("<w:vMerge w:val=\"restart\"/>");
        }
        if let Some(fill) = cell_fill(cells[0]) {
            let fill = fill.hex();
            xml!(
                out,
                "<w:shd w:val=\"clear\" w:color=\"auto\" w:fill=\"{fill}\"/>"
            );
        }
        out.push_str("</w:tcPr>");
        let before = out.len();
        for cell in cells {
            let mut place = Place::page((width - padding * 2).max(200));
            place.align = align_of(cell);
            place.style = Some("TableText");
            self.children(cell, place);
        }
        if self.story.xml.len() == before {
            self.story.xml.push_str("<w:p/>");
        }
        self.story.xml.push_str("</w:tc>");
    }
}

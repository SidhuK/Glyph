use std::ops::Range;

use hayro::{
    hayro_interpret::{
        BlendMode, ClipPath, Context, Device, DrawMode, DrawProps, Image, ImageDrawProps,
        InterpreterCache, InterpreterSettings, RenderContent, SoftMask, TransformExt as _,
        font::{Glyph, GlyphRun},
        hayro_cmap::BfString,
        interpret_page,
    },
    hayro_syntax::page::Page,
    kurbo::{Affine, BezPath, Point, Rect},
};

const ASCENT: f64 = 940.;
const DESCENT: f64 = -226.;
const USUAL_WIDTH: f64 = 500.;
const WORD_GAP: f32 = 0.18;
const SAME_LINE: f32 = 0.5;
const MOST_LETTERS: usize = 200_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Letter {
    pub text: Range<usize>,
    pub rect: [f32; 4],
    pub line: usize,
    pub forward: [f32; 2],
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PageText {
    pub text: String,
    pub letters: Vec<Letter>,
}

struct Reader {
    text: PageText,
    baseline: Option<([f32; 2], f32)>,
    line: usize,
}

impl Reader {
    fn add(&mut self, glyph: &Glyph<'_>, place: Affine) {
        let Some(found) = glyph.as_unicode() else {
            return;
        };
        let found = match found {
            BfString::Char(letter) => letter.to_string(),
            BfString::String(letters) => letters,
        };
        let width = match glyph {
            Glyph::Outline(glyph) => glyph.advance_width(),
            Glyph::Type3(glyph) => glyph.advance_width(),
        };
        let width = width.map_or(USUAL_WIDTH, f64::from);
        let bounds = place.transform_rect_bbox(Rect::new(0., DESCENT, width, ASCENT));
        let rect = [bounds.x0, bounds.y0, bounds.x1, bounds.y1].map(|side| side as f32);
        let is_plain = rect.iter().all(|side| side.is_finite());
        if !is_plain || self.text.letters.len() >= MOST_LETTERS || found.contains('\0') {
            return;
        }
        let ends = [Point::ZERO, Point::new(width, 0.), Point::new(0., 1000.)];
        let [start, end, up] = ends.map(|end| {
            let end = place * end;
            [end.x as f32, end.y as f32]
        });
        let size = (up[0] - start[0]).hypot(up[1] - start[1]);
        self.separate(start, up, size, &found);
        let from = self.text.text.len();
        self.text.text.push_str(&found);
        self.text.letters.push(Letter {
            text: from..self.text.text.len(),
            rect,
            line: self.line,
            forward: [end[0] - start[0], end[1] - start[1]],
        });
        self.baseline = Some((end, size));
    }

    fn separate(&mut self, start: [f32; 2], up: [f32; 2], size: f32, found: &str) {
        let Some((end, last_size)) = self.baseline else {
            return;
        };
        let size = size.max(last_size).max(f32::EPSILON);
        let up = [(up[0] - start[0]) / size, (up[1] - start[1]) / size];
        let gone = [start[0] - end[0], start[1] - end[1]];
        let across = (gone[0] * up[0] + gone[1] * up[1]).abs();
        let along = (gone[0] * up[1] - gone[1] * up[0]).abs();
        if across > size * SAME_LINE {
            self.line += 1;
            self.text.text.push('\n');
        } else if along > size * WORD_GAP
            && !found.starts_with(char::is_whitespace)
            && !self.text.text.ends_with(char::is_whitespace)
        {
            self.text.text.push(' ');
        }
    }
}

impl<'a> Device<'a> for Reader {
    fn draw_path(&mut self, _: &BezPath, _: DrawProps<'a>, _: &DrawMode) {}
    fn push_clip_path(&mut self, _: &ClipPath) {}
    fn push_transparency_group(
        &mut self,
        _: f32,
        _: Option<SoftMask<'a>>,
        _: BlendMode,
        _: bool,
        _: bool,
    ) {
    }
    fn draw_glyph_run(&mut self, run: &GlyphRun<'_, 'a>, props: DrawProps<'a>, _: &DrawMode) {
        for glyph in run.glyphs() {
            self.add(glyph, props.transform * glyph.transform());
        }
    }
    fn draw_image(&mut self, _: Image<'a, '_>, _: ImageDrawProps<'a>) {}
    fn pop_clip(&mut self) {}
    fn pop_transparency_group(&mut self) {}
}

pub fn read_letters(page: &Page<'_>, settings: &InterpreterSettings) -> PageText {
    let (width, height) = page.render_dimensions();
    let cache = InterpreterCache::new();
    let mut settings = settings.clone();
    settings.render_content = RenderContent::PAGE;
    let mut context = Context::new(
        page.initial_transform(true).to_kurbo(),
        Rect::new(0., 0., f64::from(width), f64::from(height)),
        &cache,
        page.xref(),
        settings,
    );
    let mut reader = Reader {
        text: PageText::default(),
        baseline: None,
        line: 0,
    };
    interpret_page(page, &mut context, &mut reader);
    reader.text
}

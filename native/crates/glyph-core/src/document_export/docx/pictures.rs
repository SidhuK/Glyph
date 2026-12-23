use super::{
    super::{
        picture::{picture_words, ExportPicture, PictureSource},
        tree::{text_of, Node, Picture, Tag},
        xml::escaped,
    },
    flow::Flow,
    paragraph::Align,
};

const TWIPS_PER_PIXEL: f32 = 15.;
const EMU_PER_PIXEL: f32 = 9525.;
const TALLEST: f32 = 820.;
const HALF_POINTS_PER_PIXEL: f32 = 1.5;

fn shown_size(picture: &Picture, found: &ExportPicture, room: i32) -> (f32, f32) {
    let ratio = found.height.max(1.) / found.width.max(1.);
    let width = match (picture.width, picture.height) {
        (Some(width), _) => width,
        (None, Some(height)) => height / ratio,
        (None, None) => found.width,
    };
    let room = room as f32 / TWIPS_PER_PIXEL;
    let width = width.min(room).min(TALLEST / ratio).max(1.);
    (width, (width * ratio).max(1.))
}

impl<'a> Flow<'_, 'a> {
    pub(super) fn picture(&mut self, picture: &'a Picture) {
        let pictures = self.shared.pictures;
        let Some(found) = pictures.get(&picture.source) else {
            return self.words(picture);
        };
        let is_own_line = matches!(
            picture.source,
            PictureSource::Mermaid(_)
                | PictureSource::Formula {
                    is_display: true,
                    ..
                }
        );
        if !is_own_line {
            return self.drawing(picture, found);
        }
        let mut place = self.place.clone();
        place.align = Some(Align::Center);
        let marks = self.marks.clone();
        self.within(place, marks, |flow| flow.drawing(picture, found));
    }

    fn words(&mut self, picture: &Picture) {
        match picture_words(picture) {
            Some(Node::Text(text)) => self.text(&text),
            Some(Node::Element(element)) => {
                let source = text_of(&element.children);
                if element.tag == Tag::Pre {
                    return self.code_block(&source, self.place.clone());
                }
                let marks = self.marks.inside(&element);
                self.inline(marks, |flow| flow.text(&source));
            }
            _ => {}
        }
    }

    fn drawing(&mut self, picture: &'a Picture, found: &'a ExportPicture) {
        let (width, height) = shown_size(picture, found, self.place.width);
        let target = self.shared.media.name(&picture.source, found);
        let relation = self.story.relations.part("image", &target);
        let id = self.shared.next_id();
        let name = target.rsplit('/').next().unwrap_or(&target);
        let alt = escaped(&picture.alt);
        let [cx, cy] = [width, height].map(|side| (side * EMU_PER_PIXEL) as i64);
        let is_inline = matches!(
            picture.source,
            PictureSource::Formula {
                is_display: false,
                ..
            }
        );
        let lowered = if is_inline {
            (found.below_baseline * height / found.height.max(1.) * HALF_POINTS_PER_PIXEL).round()
        } else {
            0.
        };
        let mut marks = self.marks.clone();
        marks.linked = false;
        marks.fill = None;
        marks.underlined = false;
        let properties = marks.properties(false, lowered as i32);
        let run = format!(
            "<w:r>{properties}<w:drawing><wp:inline distT=\"0\" distB=\"0\" distL=\"0\" distR=\"0\">\
             <wp:extent cx=\"{cx}\" cy=\"{cy}\"/><wp:docPr id=\"{id}\" name=\"Picture {id}\" descr=\"{alt}\"/>\
             <wp:cNvGraphicFramePr><a:graphicFrameLocks noChangeAspect=\"1\"/></wp:cNvGraphicFramePr>\
             <a:graphic><a:graphicData uri=\"http://schemas.openxmlformats.org/drawingml/2006/picture\">\
             <pic:pic><pic:nvPicPr><pic:cNvPr id=\"{id}\" name=\"{name}\" descr=\"{alt}\"/><pic:cNvPicPr/></pic:nvPicPr>\
             <pic:blipFill><a:blip r:embed=\"{relation}\"/><a:stretch><a:fillRect/></a:stretch></pic:blipFill>\
             <pic:spPr><a:xfrm><a:off x=\"0\" y=\"0\"/><a:ext cx=\"{cx}\" cy=\"{cy}\"/></a:xfrm>\
             <a:prstGeom prst=\"rect\"><a:avLst/></a:prstGeom></pic:spPr></pic:pic></a:graphicData></a:graphic>\
             </wp:inline></w:drawing></w:r>"
        );
        let run = marks.linking(&run);
        self.paragraph().push(&run);
    }
}

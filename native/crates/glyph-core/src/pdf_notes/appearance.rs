use lopdf::{dictionary, Dictionary, Object, ObjectId, Stream, StringFormat};

use super::{
    helvetica::{encode, text_size},
    outline::outline,
    values::{fill_color, number, numbers, short},
    NoteShape, PdfNote, Quad, TEXT_LEADING,
};

fn form(content: String, rect: [f32; 4], resources: Dictionary) -> Stream {
    let form = dictionary! {
        "FormType" => 1,
        "Subtype" => "Form",
        "Type" => "XObject",
        "BBox" => numbers(rect),
        "Resources" => resources,
    };
    Stream::new(form, content.into_bytes()).with_compression(false)
}

fn multiplied() -> Dictionary {
    dictionary! {
        "ExtGState" => dictionary! { "R0" => dictionary! { "BM" => "Multiply" } },
    }
}

fn highlight(color: [f32; 3], quads: &[Quad], page: [f32; 2]) -> ([f32; 4], Stream) {
    let outline = outline(quads, page);
    let paths = outline.paths.iter().map(|path| {
        let steps = path.iter().zip(0..).map(|([x, y], at)| {
            let step = if at == 0 { "m" } else { "l" };
            format!("{} {} {step}\n", short(*x), short(*y))
        });
        steps.collect::<String>() + "h\n"
    });
    let content = format!(
        "{}\n/R0 gs\n{}f*",
        fill_color(color),
        paths.collect::<String>()
    );
    (outline.rect, form(content, outline.rect, multiplied()))
}

fn stroke(note: &PdfNote, points: &[[f32; 2]], thickness: f32) -> Stream {
    let steps = points.iter().zip(0..).map(|([x, y], at)| {
        let step = if at == 0 { "m" } else { "l" };
        format!("{} {} {step}\n", short(*x), short(*y))
    });
    let color = fill_color(note.color).to_uppercase();
    let content = format!(
        "{color}\n/R0 gs\n{} w 0 J 1 j\n{}S",
        short(thickness),
        steps.collect::<String>()
    );
    form(content, note.rect, multiplied())
}

fn escaped(line: Vec<u8>) -> Vec<u8> {
    line.into_iter()
        .flat_map(|byte| match byte {
            b'(' | b')' | b'\\' => vec![b'\\', byte],
            _ => vec![byte],
        })
        .collect()
}

fn text(note: &PdfNote, text: &str, size: f32, font: ObjectId) -> Option<Stream> {
    let lines: Vec<Vec<u8>> = text
        .split('\n')
        .map(|line| encode(line).map(escaped))
        .collect::<Option<_>>()?;
    let [left, bottom, right, top] = note.rect;
    let (width, height) = match note.rotation.rem_euclid(180) {
        0 => (right - left, top - bottom),
        _ => (top - bottom, right - left),
    };
    let (text_width, text_height) = text_size(text, size);
    let fit = (width / text_width.max(1.))
        .min(height / text_height)
        .min(1.);
    let (matrix, x, y) = match note.rotation.rem_euclid(360) {
        90 => ("0 1 -1 0", bottom, -left),
        180 => ("-1 0 0 -1", -right, -bottom),
        270 => ("0 -1 1 0", -top, right),
        _ => ("1 0 0 1", left, top),
    };
    let mut content = format!(
        "q\n{matrix} 0 0 cm\n{x} {} {width} {height} re W n\nBT\n{}\n0 Tc /Helv {} Tf\n{x} {} Td (",
        y - height,
        fill_color(note.color),
        short(size * fit),
        y - size,
    )
    .into_bytes();
    let next = format!(") Tj\n0 -{} Td (", short(size * TEXT_LEADING));
    content.extend(lines.join(next.as_bytes()));
    content.extend(b") Tj\nET\nQ");
    let fonts = dictionary! { "Font" => dictionary! { "Helv" => font } };
    let mut drawn = form(String::new(), note.rect, fonts);
    let turned = [1., 0., 0., 1., -left, -bottom];
    drawn
        .dict
        .set("Matrix", Object::Array(turned.map(number).to_vec()));
    drawn.set_plain_content(content);
    Some(drawn)
}

pub(super) fn default_look(note: &PdfNote, size: f32) -> Object {
    let look = format!("/Helv {} Tf {}", short(size), fill_color(note.color));
    Object::String(look.into_bytes(), StringFormat::Literal)
}

pub(super) fn helvetica() -> Dictionary {
    dictionary! {
        "BaseFont" => "Helvetica",
        "Type" => "Font",
        "Subtype" => "Type1",
        "Encoding" => "WinAnsiEncoding",
    }
}

pub(super) fn drawn(
    note: &PdfNote,
    page: [f32; 2],
    font: impl FnOnce() -> ObjectId,
) -> ([f32; 4], Option<Stream>) {
    match &note.shape {
        NoteShape::Highlight(quads) => {
            let (rect, drawn) = highlight(note.color, quads, page);
            (rect, Some(drawn))
        }
        NoteShape::Stroke { points, thickness } => {
            (note.rect, Some(stroke(note, points, *thickness)))
        }
        NoteShape::Text { text: words, size } => (note.rect, text(note, words, *size, font())),
    }
}

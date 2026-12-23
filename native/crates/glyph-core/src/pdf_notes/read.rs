use lopdf::{Dictionary, Document};

use super::{
    document::PdfDocument,
    quads_rect,
    values::{read_numbers, read_rect, read_text},
    NoteShape, PdfNote, Quad, STROKE_THICKNESS, TEXT_NOTE_SIZE,
};

fn read_color(document: &Document, dictionary: &Dictionary) -> Option<[f32; 3]> {
    rgb(&read_numbers(document, dictionary, b"C")?)
}

fn rgb(values: &[f32]) -> Option<[f32; 3]> {
    match *values {
        [gray] => Some([gray; 3]),
        [red, green, blue] => Some([red, green, blue]),
        [cyan, magenta, yellow, black] => {
            Some([cyan, magenta, yellow].map(|ink| (1. - ink) * (1. - black)))
        }
        _ => None,
    }
}

fn text_look(document: &Document, dictionary: &Dictionary) -> (f32, [f32; 3]) {
    let look = dictionary
        .get_deref(b"DA", document)
        .ok()
        .and_then(|look| look.as_str().ok())
        .map(String::from_utf8_lossy)
        .unwrap_or_default();
    let (mut size, mut color, mut values) = (TEXT_NOTE_SIZE, [0.; 3], Vec::new());
    for token in look.split_ascii_whitespace() {
        match token {
            "Tf" => {
                size = values
                    .last()
                    .copied()
                    .filter(|size| *size > 0.)
                    .unwrap_or(size)
            }
            "g" | "rg" | "k" => color = rgb(&values).unwrap_or(color),
            _ => {
                if let Ok(value) = token.parse::<f32>() {
                    values.push(value);
                    continue;
                }
            }
        }
        values.clear();
    }
    (size, color)
}

fn quads(document: &Document, dictionary: &Dictionary) -> Option<Vec<Quad>> {
    let values = read_numbers(document, dictionary, b"QuadPoints")?;
    let quads: Vec<Quad> = values
        .chunks_exact(8)
        .filter_map(|quad| quad.try_into().ok())
        .collect();
    (!quads.is_empty()).then_some(quads)
}

fn stroke(document: &Document, dictionary: &Dictionary) -> Option<NoteShape> {
    let kind = dictionary.get_deref(b"IT", document).ok()?.as_name().ok()?;
    if kind != b"InkHighlight" {
        return None;
    }
    let lists = dictionary
        .get_deref(b"InkList", document)
        .ok()?
        .as_array()
        .ok()?;
    let values = document
        .dereference(lists.first()?)
        .ok()?
        .1
        .as_array()
        .ok()?;
    let values: Vec<f32> = values
        .iter()
        .filter_map(|value| value.as_float().ok())
        .collect();
    let style = dictionary.get_deref(b"BS", document).ok()?.as_dict().ok()?;
    let width = style.get_deref(b"W", document).ok()?.as_float().ok();
    Some(NoteShape::Stroke {
        points: values
            .chunks_exact(2)
            .map(|point| [point[0], point[1]])
            .collect(),
        thickness: width.unwrap_or(STROKE_THICKNESS),
    })
}

fn read_note(
    document: &Document,
    dictionary: &Dictionary,
    page: usize,
    source: (u32, u16),
) -> Option<PdfNote> {
    let contents = dictionary
        .get_deref(b"Contents", document)
        .ok()
        .and_then(read_text)
        .unwrap_or_default();
    let (shape, color, comment) = match dictionary
        .get_deref(b"Subtype", document)
        .ok()?
        .as_name()
        .ok()?
    {
        b"Highlight" => (
            NoteShape::Highlight(quads(document, dictionary)?),
            read_color(document, dictionary).unwrap_or([1., 1., 0.]),
            contents,
        ),
        b"Ink" => (
            stroke(document, dictionary)?,
            read_color(document, dictionary)?,
            contents,
        ),
        b"FreeText" if !contents.trim().is_empty() => {
            let (size, color) = text_look(document, dictionary);
            (
                NoteShape::Text {
                    text: contents,
                    size,
                },
                color,
                String::new(),
            )
        }
        _ => return None,
    };
    let rect = match &shape {
        NoteShape::Highlight(quads) => {
            read_rect(document, dictionary).unwrap_or_else(|| quads_rect(quads))
        }
        _ => read_rect(document, dictionary)?,
    };
    let rotation = dictionary.get_deref(b"Rotate", document).ok();
    let looks = dictionary.get_deref(b"AP", document).ok();
    let looks = looks.and_then(|looks| looks.as_dict().ok());
    Some(PdfNote {
        source: Some(source),
        page,
        rect,
        shape,
        color,
        rotation: rotation.and_then(|turn| turn.as_i64().ok()).unwrap_or(0),
        comment,
        is_drawn: looks.is_some_and(|looks| looks.has(b"N")),
    })
}

pub(super) fn read_notes(pdf: &PdfDocument) -> Vec<PdfNote> {
    let document = pdf.read();
    (0..pdf.page_count())
        .flat_map(|page| {
            pdf.annotations(page)
                .into_iter()
                .map(move |annotation| (page, annotation))
        })
        .filter_map(|(page, annotation)| {
            let source = annotation.as_reference().ok()?;
            read_note(
                document,
                document.get_dictionary(source).ok()?,
                page,
                source,
            )
        })
        .collect()
}

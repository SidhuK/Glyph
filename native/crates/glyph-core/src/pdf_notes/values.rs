use lopdf::{Dictionary, Document, Object, StringFormat};

pub fn number(value: f32) -> Object {
    Object::Real(f64::from(value))
}

pub fn numbers(values: impl IntoIterator<Item = f32>) -> Object {
    Object::Array(values.into_iter().map(number).collect())
}

pub fn name(value: &str) -> Object {
    Object::Name(value.as_bytes().to_vec())
}

pub fn text(value: &str) -> Object {
    let bytes = if value.is_ascii() {
        value.as_bytes().to_vec()
    } else {
        let units = value.encode_utf16().flat_map(u16::to_be_bytes);
        [0xfe, 0xff].into_iter().chain(units).collect()
    };
    Object::String(bytes, StringFormat::Literal)
}

pub fn read_text(object: &Object) -> Option<String> {
    let text = lopdf::decode_text_string(object).ok()?;
    Some(text.replace("\r\n", "\n").replace('\r', "\n"))
}

pub fn read_numbers(document: &Document, dictionary: &Dictionary, key: &[u8]) -> Option<Vec<f32>> {
    let values = dictionary.get_deref(key, document).ok()?.as_array().ok()?;
    let values: Vec<f32> = values
        .iter()
        .map(|value| document.dereference(value).ok()?.1.as_float().ok())
        .collect::<Option<_>>()?;
    values
        .iter()
        .all(|value| value.is_finite())
        .then_some(values)
}

pub fn read_rect(document: &Document, dictionary: &Dictionary) -> Option<[f32; 4]> {
    let [a, b, c, d] = read_numbers(document, dictionary, b"Rect")?
        .try_into()
        .ok()?;
    Some([a.min(c), b.min(d), a.max(c), b.max(d)])
}

pub fn short(value: f32) -> String {
    let rounded = (value * 100.).round() / 100.;
    format!("{rounded}")
}

pub fn fill_color([red, green, blue]: [f32; 3]) -> String {
    if red == green && green == blue {
        return format!("{} g", short(red));
    }
    format!("{} {} {} rg", short(red), short(green), short(blue))
}

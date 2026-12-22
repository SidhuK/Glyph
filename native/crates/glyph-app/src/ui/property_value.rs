use gpui::SharedString;

pub(super) fn normalized(value: &str) -> String {
    value
        .to_lowercase()
        .split(|character: char| character == '_' || character == '-' || character.is_whitespace())
        .filter(|word| !word.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

pub(super) fn custom_label(value: &str) -> SharedString {
    value.trim().to_owned().into()
}

use gpui::SharedString;

const LENGTH: usize = 120;

pub fn brief(text: &str) -> SharedString {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= LENGTH {
        return line.into();
    }
    let start: String = line.chars().take(LENGTH - 1).collect();
    format!("{start}…").into()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_texts_become_one_short_line() {
        assert_eq!(brief("two\n  lines"), "two lines");
        assert_eq!(brief(&"ö".repeat(400)).chars().count(), LENGTH);
    }
}

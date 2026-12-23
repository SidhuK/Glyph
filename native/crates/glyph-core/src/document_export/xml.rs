macro_rules! xml {
    ($out:expr, $($part:tt)*) => {{
        use std::fmt::Write as _;
        write!($out, $($part)*).expect("text accepts writes");
    }};
}

pub(super) use xml;

fn is_xml_char(letter: char) -> bool {
    matches!(letter, '\t' | '\n' | '\r' | ' '..='\u{d7ff}' | '\u{e000}'..='\u{fffd}' | '\u{10000}'..)
}

pub(super) fn escape_xml(text: &str, out: &mut String) {
    for letter in text.chars().filter(|letter| is_xml_char(*letter)) {
        match letter {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&#39;"),
            _ => out.push(letter),
        }
    }
}

pub(super) fn escaped(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    escape_xml(text, &mut out);
    out
}

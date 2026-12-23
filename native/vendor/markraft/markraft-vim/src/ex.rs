//! The `:` commands that take arguments, read from a command line.
//!
//! The host owns the command line: it shows it, and it runs what a line asks
//! for. This module only reads a line, so that the syntax is in one place and
//! has tests of its own.

/// `:s/pattern/replacement/flags`, with `%` before it for the whole note.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Substitute {
    /// A regular expression in the syntax of the `regex` crate. A delimiter
    /// that the line escaped is here without its backslash.
    pub pattern: String,
    /// What each hit becomes, in the template syntax of the `regex` crate:
    /// `&` and `\1` of the line are `${0}` and `${1}` here.
    pub replacement: String,
    /// `%`: every line. Otherwise the line of the caret.
    pub whole_note: bool,
    /// `g`: every hit of a line. Otherwise the first.
    pub every: bool,
    /// `i`: letters match in either case. `I`: exact case. `None` when the line
    /// says neither.
    pub ignore_case: Option<bool>,
}

/// Read `line`, the text after the `:`, as a substitution. `None` when it is
/// another command, when it has no pattern yet, or when it names a range or a
/// flag that is not one of those above.
pub fn substitute(line: &str) -> Option<Substitute> {
    let line = line.trim_start();
    let (whole_note, line) = match line.strip_prefix('%') {
        Some(rest) => (true, rest.trim_start()),
        None => (false, line),
    };
    // `s`, `su` and on to `substitute`, then the delimiter.
    let name = line
        .find(|c: char| !c.is_ascii_alphabetic())
        .map(|end| &line[..end])?;
    if name.is_empty() || !"substitute".starts_with(name) {
        return None;
    }
    let mut rest = line[name.len()..].chars();
    let delimiter = rest.next()?;
    if delimiter.is_alphanumeric() || delimiter.is_whitespace() || "\\\"|".contains(delimiter) {
        return None;
    }
    let mut parts = [String::new(), String::new(), String::new()];
    let mut part = 0;
    while let Some(c) = rest.next() {
        if part == 2 {
            parts[2].push(c);
        } else if c == delimiter {
            part += 1;
        } else if c == '\\' {
            let escaped = rest.next();
            parts[part].push_str(&match (part, escaped) {
                (_, Some(c)) if c == delimiter => c.to_string(),
                (1, Some(c @ '0'..='9')) => format!("${{{c}}}"),
                (1, Some(c @ ('&' | '\\'))) => c.to_string(),
                (_, Some(c)) => format!("\\{c}"),
                (_, None) => "\\".to_owned(),
            });
        } else if part == 1 && c == '&' {
            parts[1].push_str("${0}");
        } else {
            parts[part].push(c);
        }
    }
    let [pattern, replacement, flags] = parts;
    if pattern.is_empty() {
        return None;
    }
    let mut substitute = Substitute {
        pattern,
        replacement,
        whole_note,
        every: false,
        ignore_case: None,
    };
    for flag in flags.trim().chars() {
        match flag {
            'g' => substitute.every = true,
            'i' => substitute.ignore_case = Some(true),
            'I' => substitute.ignore_case = Some(false),
            _ => return None,
        }
    }
    Some(substitute)
}

#[cfg(test)]
#[cfg_attr(coverage_nightly, coverage(off))]
mod tests {
    use super::*;

    fn read(line: &str) -> (String, String, bool, bool, Option<bool>) {
        let s = substitute(line).unwrap_or_else(|| panic!("{line:?} is a substitution"));
        (
            s.pattern,
            s.replacement,
            s.whole_note,
            s.every,
            s.ignore_case,
        )
    }

    #[test]
    fn a_line_and_the_whole_note() {
        assert_eq!(
            read("s/old/new/"),
            ("old".into(), "new".into(), false, false, None)
        );
        assert_eq!(
            read("%s/old/new/g"),
            ("old".into(), "new".into(), true, true, None)
        );
        assert_eq!(
            read("% substitute/old/new/gi"),
            ("old".into(), "new".into(), true, true, Some(true))
        );
        // The last delimiter, and the replacement with it, can be left out.
        assert_eq!(read("s/old/new").1, "new");
        assert_eq!(read("s/old").1, "");
        assert_eq!(read("s/old/").1, "");
    }

    #[test]
    fn the_last_case_flag_decides() {
        assert_eq!(read("s/a/b/iIi").4, Some(true));
        assert_eq!(read("s/a/b/iI").4, Some(false));
    }

    #[test]
    fn any_punctuation_delimits_and_is_escaped_with_a_backslash() {
        assert_eq!(read("s#a/b#c/d#").0, "a/b");
        assert_eq!(read("s#a/b#c/d#").1, "c/d");
        assert_eq!(read(r"s/a\/b/c\/d/").0, "a/b");
        assert_eq!(read(r"s/a\/b/c\/d/").1, "c/d");
        // Every other escape of the pattern is the regular expression's.
        assert_eq!(read(r"s/\d+\.\w/x/").0, r"\d+\.\w");
    }

    #[test]
    fn the_replacement_names_groups_as_the_command_line_does() {
        assert_eq!(read(r"s/(a)(b)/\2\1/").1, "${2}${1}");
        assert_eq!(read(r"s/a/[&]/").1, "[${0}]");
        assert_eq!(read(r"s/a/\&\\/").1, r"&\");
        // The template's own syntax goes through as it is.
        assert_eq!(read(r"s/(?<n>a)/${n}$1/").1, "${n}$1");
        assert_eq!(read(r"s/a/b\").1, r"b\");
    }

    #[test]
    fn what_is_not_a_substitution() {
        for line in [
            "",
            "s",
            "w",
            "set",
            "sx/a/b/",
            "s/",
            "s//b/",
            "s a b",
            "s/a/b/x",
            "s/a/b/c",
            "1,5s/a/b/",
            "'<,'>s/a/b/",
        ] {
            assert_eq!(substitute(line), None, "{line:?}");
        }
    }
}

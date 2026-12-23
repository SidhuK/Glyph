const BOM: &str = "\u{feff}";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FrontMatter {
    pub bom: bool,
    pub block: String,
}

impl FrontMatter {
    pub fn unread(text: &str) -> (Self, &str) {
        let rest = text.strip_prefix(BOM);
        let front = Self {
            bom: rest.is_some(),
            block: String::new(),
        };
        (front, rest.unwrap_or(text))
    }

    pub fn split(text: &str) -> (Self, &str) {
        let (bom, text) = match text.strip_prefix(BOM) {
            Some(rest) => (true, rest),
            None => (false, text),
        };
        let end = block_end(text).unwrap_or(0);
        let block = text[..end].to_owned();
        (Self { bom, block }, &text[end..])
    }

    pub fn join(&self, body: &str) -> String {
        let bom = if self.bom { BOM } else { "" };
        let is_open_line = !self.block.is_empty() && !self.block.ends_with('\n');
        let newline = match is_open_line && !body.is_empty() {
            true if self.block.contains("\r\n") => "\r\n",
            true => "\n",
            false => "",
        };
        [bom, &self.block, newline, body].concat()
    }

    pub fn is_empty(&self) -> bool {
        self.block.is_empty()
    }

    pub fn yaml(&self) -> &str {
        let inner = self
            .block
            .strip_prefix("---\r\n")
            .or_else(|| self.block.strip_prefix("---\n"))
            .unwrap_or_default();
        let inner = inner.trim_end_matches(['\r', '\n']);
        inner
            .strip_suffix("---")
            .unwrap_or_default()
            .trim_end_matches(['\r', '\n'])
    }
}

fn block_end(text: &str) -> Option<usize> {
    let opening = text.split_inclusive('\n').next()?;
    if !matches!(opening, "---\n" | "---\r\n") {
        return None;
    }
    let mut at = opening.len();
    let mut lines = text[at..].split_inclusive('\n');
    at += lines.next()?.len();
    for line in lines {
        at += line.len();
        if matches!(line, "---\n" | "---\r\n" | "---") {
            return Some(at);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splitting_and_joining_gives_back_every_byte() {
        let texts = [
            "",
            "body",
            "---\ntitle: A\n---\nbody",
            "\u{feff}---\r\ntitle: A\r\n---\r\n\r\nbody",
            "---\nnot closed\nbody",
            "---\n---\nbody",
            "---\ntitle: A\n---",
        ];
        for text in texts {
            let (front, body) = FrontMatter::split(text);
            assert_eq!(front.join(body), text);
        }
    }

    #[test]
    fn only_a_closed_block_is_front_matter() {
        let split = |text: &str| {
            let (front, body) = FrontMatter::split(text);
            (front.yaml().to_owned(), body.to_owned())
        };
        let owned = |yaml: &str, body: &str| (yaml.to_owned(), body.to_owned());
        assert_eq!(split("---\na: 1\nb: 2\n---\nx"), owned("a: 1\nb: 2", "x"));
        assert_eq!(split("---\r\na: 1\r\n---\r\nx"), owned("a: 1", "x"));
        assert_eq!(split("---\na: 1\n---"), owned("a: 1", ""));
        let (front, _) = FrontMatter::split("---\r\na: 1\r\n---");
        assert_eq!(front.join("typed"), "---\r\na: 1\r\n---\r\ntyped");
        assert_eq!(split("---\nx\n\nrule"), owned("", "---\nx\n\nrule"));
        assert_eq!(split("---\n---\nx"), owned("", "---\n---\nx"));
    }
}

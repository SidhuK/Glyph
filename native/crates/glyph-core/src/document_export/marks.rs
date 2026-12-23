use std::collections::HashSet;

use super::markdown::Insert;

const PRIVATE_LETTERS: std::ops::RangeInclusive<char> = '\u{e000}'..='\u{f8ff}';

#[derive(Clone, Copy, Debug)]
pub(super) struct Marks {
    open: char,
    close: char,
}

impl Marks {
    pub fn unused_in(text: &str) -> Option<Self> {
        let used: HashSet<char> = text
            .chars()
            .filter(|letter| PRIVATE_LETTERS.contains(letter))
            .collect();
        let mut free = PRIVATE_LETTERS.filter(|letter| !used.contains(letter));
        Some(Self {
            open: free.next()?,
            close: free.next()?,
        })
    }

    pub fn write(self, index: usize) -> String {
        format!("{}{index}{}", self.open, self.close)
    }

    pub fn split(self, text: &str, mut part: impl FnMut(Result<usize, &str>)) {
        let mut rest = text;
        while let Some((before, after)) = rest.split_once(self.open) {
            if !before.is_empty() {
                part(Err(before));
            }
            rest = after;
            let Some((index, after)) = after.split_once(self.close) else {
                continue;
            };
            if let Ok(index) = index.parse() {
                part(Ok(index));
                rest = after;
            }
        }
        if !rest.is_empty() {
            part(Err(rest));
        }
    }

    pub fn as_written(self, text: &str, inserts: &[Insert]) -> Option<String> {
        text.contains(self.open).then(|| {
            let mut out = String::new();
            self.split(text, |part| match part {
                Err(text) => out.push_str(text),
                Ok(index) => {
                    if let Some(Insert::Wiki(link)) = inserts.get(index) {
                        out.push_str(&link.to_markdown());
                    }
                }
            });
            out
        })
    }
}

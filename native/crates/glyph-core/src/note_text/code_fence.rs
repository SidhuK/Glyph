#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CodeFenceTracker {
    open: Option<(char, usize)>,
}

fn code_fence(line: &str) -> Option<(char, usize)> {
    let trimmed = line.trim();
    let marker = trimmed.chars().next()?;
    if !matches!(marker, '`' | '~') {
        return None;
    }
    let length = trimmed
        .chars()
        .take_while(|letter| *letter == marker)
        .count();
    (length >= 3).then_some((marker, length))
}

impl CodeFenceTracker {
    pub fn update(&mut self, line: &str) -> bool {
        let Some((marker, length)) = code_fence(line) else {
            return false;
        };
        match self.open {
            None => {
                self.open = Some((marker, length));
                true
            }
            Some((open_marker, open_length))
                if open_marker == marker
                    && length >= open_length
                    && line.trim().len() == length =>
            {
                self.open = None;
                true
            }
            Some(_) => false,
        }
    }

    pub fn is_code_line(&mut self, line: &str) -> bool {
        self.update(line) || self.is_inside()
    }

    pub fn is_inside(&self) -> bool {
        self.open.is_some()
    }
}

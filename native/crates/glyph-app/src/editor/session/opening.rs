use crate::editor::EditorMode;

const LARGE_NOTE: usize = 100_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OpenAs {
    pub mode: EditorMode,
    pub raw_when_large: bool,
}

impl From<EditorMode> for OpenAs {
    fn from(mode: EditorMode) -> Self {
        Self {
            mode,
            raw_when_large: false,
        }
    }
}

impl OpenAs {
    pub fn mode_for(self, text: &str) -> EditorMode {
        if self.raw_when_large && is_large(text) {
            EditorMode::Raw
        } else {
            self.mode
        }
    }
}

pub fn is_large(text: &str) -> bool {
    text.len() >= LARGE_NOTE && text.encode_utf16().nth(LARGE_NOTE - 1).is_some()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_large_note_opens_as_raw_text() {
        let open = OpenAs {
            mode: EditorMode::Preview,
            raw_when_large: true,
        };
        let text = "é".repeat(LARGE_NOTE);
        assert_eq!(open.mode_for(&text), EditorMode::Raw);
        assert_eq!(open.mode_for(&text[2..]), EditorMode::Preview);
        let anywhere = OpenAs::from(EditorMode::Edit);
        assert_eq!(anywhere.mode_for(&text), EditorMode::Edit);
    }
}

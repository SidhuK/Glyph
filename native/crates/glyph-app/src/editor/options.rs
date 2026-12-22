use super::EditorMode;
use crate::theme::HeadingPalette;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WidthMode {
    #[default]
    Compact,
    Comfortable,
    Wide,
}

impl WidthMode {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "compact" => Some(Self::Compact),
            "comfortable" => Some(Self::Comfortable),
            "wide" => Some(Self::Wide),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FocusMode {
    #[default]
    Off,
    Paragraph,
    Sentence,
}

impl FocusMode {
    pub fn from_id(id: &str) -> Option<Self> {
        match id {
            "off" => Some(Self::Off),
            "paragraph" => Some(Self::Paragraph),
            "sentence" => Some(Self::Sentence),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EditorSettings {
    pub colorful_headings: bool,
    pub heading_palette: HeadingPalette,
    pub heading_prefixes: bool,
    pub collapsible_headings: bool,
    pub collapsible_lists: bool,
    pub focus: FocusMode,
    pub people_mentions: bool,
    pub format_bar: bool,
    pub front_matter_in_editor: bool,
    pub spell_check: bool,
    pub vim: bool,
    pub raw_live_preview: bool,
    pub contents: bool,
    pub zen: bool,
    pub width: WidthMode,
    pub mode: EditorMode,
}

impl Default for EditorSettings {
    fn default() -> Self {
        Self {
            colorful_headings: false,
            heading_palette: HeadingPalette::default(),
            heading_prefixes: true,
            collapsible_headings: false,
            collapsible_lists: false,
            focus: FocusMode::Off,
            people_mentions: false,
            format_bar: true,
            front_matter_in_editor: false,
            spell_check: true,
            vim: false,
            raw_live_preview: false,
            contents: true,
            zen: false,
            width: WidthMode::default(),
            mode: EditorMode::default(),
        }
    }
}

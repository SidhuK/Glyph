use super::model::AppSettings;
use super::options::*;
use crate::dates::DateDisplayFormat;
use crate::language::AppLanguage;
use crate::themes::{custom_theme_id, HeadingPaletteId, ThemeOption, DARK_THEMES, LIGHT_THEMES};
use crate::ui_text::UiText;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ChoiceLabel {
    Text(String),
    Key(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingChoice {
    pub value: String,
    pub label: ChoiceLabel,
}

impl SettingChoice {
    fn text(value: &str, label: &str) -> Self {
        Self {
            value: value.to_string(),
            label: ChoiceLabel::Text(label.to_string()),
        }
    }

    fn key(value: &str, key: String) -> Self {
        Self {
            value: value.to_string(),
            label: ChoiceLabel::Key(key),
        }
    }

    pub fn label(&self, text: &dyn UiText) -> String {
        match &self.label {
            ChoiceLabel::Text(label) => label.clone(),
            ChoiceLabel::Key(key) => text.text(key, &[]),
        }
    }
}

impl FileTreeSortMode {
    pub fn label_key(self) -> &'static str {
        match self {
            Self::NameAsc => "shell:sort.nameAsc",
            Self::NameDesc => "shell:sort.nameDesc",
            Self::ModifiedDesc => "shell:sort.modifiedNewest",
            Self::ModifiedAsc => "shell:sort.modifiedOldest",
            Self::CreatedDesc => "shell:sort.createdNewest",
            Self::CreatedAsc => "shell:sort.createdOldest",
        }
    }
}

pub(super) fn languages(_: &AppSettings) -> Vec<SettingChoice> {
    AppLanguage::ALL
        .iter()
        .map(|language| SettingChoice::text(language.as_str(), language.native_label()))
        .collect()
}

pub(super) fn date_formats(_: &AppSettings) -> Vec<SettingChoice> {
    DateDisplayFormat::ALL
        .iter()
        .map(|format| SettingChoice::text(format.as_str(), format.option_label()))
        .collect()
}

pub(super) fn theme_modes(_: &AppSettings) -> Vec<SettingChoice> {
    ThemeMode::ALL
        .iter()
        .map(|mode| {
            let key = format!("settings.appearance:theme.modes.{mode}.label");
            SettingChoice::key(mode.as_str(), key)
        })
        .collect()
}

fn with_custom_themes(built_in: &[ThemeOption], settings: &AppSettings) -> Vec<SettingChoice> {
    let custom = settings
        .ui
        .custom_themes
        .iter()
        .map(|theme| SettingChoice::text(&custom_theme_id(&theme.name), &theme.name));
    built_in
        .iter()
        .map(|theme| SettingChoice::text(theme.id, theme.label))
        .chain(custom)
        .collect()
}

pub(super) fn light_themes(settings: &AppSettings) -> Vec<SettingChoice> {
    with_custom_themes(&LIGHT_THEMES, settings)
}

pub(super) fn dark_themes(settings: &AppSettings) -> Vec<SettingChoice> {
    with_custom_themes(&DARK_THEMES, settings)
}

pub(super) fn window_frames(_: &AppSettings) -> Vec<SettingChoice> {
    [WindowFrame::Frameless, WindowFrame::Frame]
        .iter()
        .map(|frame| {
            let key = format!("settings.appearance:layout.windowFrame.options.{frame}.label");
            SettingChoice::key(frame.as_str(), key)
        })
        .collect()
}

pub(super) fn ai_modes(_: &AppSettings) -> Vec<SettingChoice> {
    vec![
        SettingChoice::text("chat", "Chat"),
        SettingChoice::text("create", "Create"),
    ]
}

pub(super) fn attachment_modes(_: &AppSettings) -> Vec<SettingChoice> {
    AttachmentStorageMode::ALL
        .iter()
        .map(|mode| {
            let label = match mode {
                AttachmentStorageMode::SpaceRoot => "Space root",
                AttachmentStorageMode::SpecificFolder => "Specific folder",
                AttachmentStorageMode::NoteFolder => "Note folder",
                AttachmentStorageMode::NoteSubfolder => "Note subfolder",
            };
            SettingChoice::text(mode.as_str(), label)
        })
        .collect()
}

pub(super) fn heading_palettes(_: &AppSettings) -> Vec<SettingChoice> {
    HeadingPaletteId::ALL
        .iter()
        .map(|palette| {
            let key = format!("settings.general:editor.colorfulHeadings.palette.options.{palette}");
            SettingChoice::key(palette.as_str(), key)
        })
        .collect()
}

pub(super) fn width_modes(_: &AppSettings) -> Vec<SettingChoice> {
    EditorWidthMode::ALL
        .iter()
        .map(|mode| {
            let label = match mode {
                EditorWidthMode::Compact => "Compact",
                EditorWidthMode::Comfortable => "Comfortable",
                EditorWidthMode::Wide => "Wide",
            };
            SettingChoice::text(mode.as_str(), label)
        })
        .collect()
}

pub(super) fn editor_modes(_: &AppSettings) -> Vec<SettingChoice> {
    [
        EditorViewMode::Rich,
        EditorViewMode::Preview,
        EditorViewMode::Plain,
    ]
    .iter()
    .map(|mode| {
        let key = format!("settings.general:editor.defaultEditorMode.options.{mode}");
        SettingChoice::key(mode.as_str(), key)
    })
    .collect()
}

pub(super) fn focus_modes(_: &AppSettings) -> Vec<SettingChoice> {
    FocusMode::ALL
        .iter()
        .map(|mode| {
            let key = format!("settings.general:editor.focusMode.options.{mode}");
            SettingChoice::key(mode.as_str(), key)
        })
        .collect()
}

pub(super) fn sort_modes(_: &AppSettings) -> Vec<SettingChoice> {
    FileTreeSortMode::ALL
        .iter()
        .map(|mode| SettingChoice::key(mode.as_str(), mode.label_key().to_string()))
        .collect()
}

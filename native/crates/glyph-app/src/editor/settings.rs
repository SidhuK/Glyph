use glyph_core::settings::AppSettings;
use gpui::{App, Global};

use super::{EditorMode, EditorSettings, FocusMode, WidthMode};
use crate::theme::HeadingPalette;

#[derive(Clone, Copy, Debug, Default)]
pub struct ActiveSettings(EditorSettings);

impl Global for ActiveSettings {}

impl ActiveSettings {
    pub fn get(cx: &App) -> EditorSettings {
        cx.try_global::<Self>().copied().unwrap_or_default().0
    }

    pub fn update(cx: &mut App, change: impl FnOnce(&mut EditorSettings)) {
        let mut settings = Self::get(cx);
        change(&mut settings);
        if settings != Self::get(cx) {
            cx.set_global(Self(settings));
        }
    }

    pub fn follow(stored: &AppSettings, cx: &mut App) {
        let settings = EditorSettings::from(stored);
        Self::update(cx, |held| *held = settings);
    }
}

impl From<&AppSettings> for EditorSettings {
    fn from(settings: &AppSettings) -> Self {
        let stored = &settings.editor;
        Self {
            colorful_headings: stored.colorful_headings,
            heading_palette: HeadingPalette::from_id(stored.heading_palette_id.as_str())
                .unwrap_or_default(),
            heading_prefixes: stored.show_heading_prefixes,
            collapsible_headings: stored.show_collapsible_headings,
            collapsible_lists: stored.show_collapsible_lists,
            focus: FocusMode::from_id(stored.focus_mode.as_str()).unwrap_or_default(),
            people_mentions: stored.enable_people_mentions_as_tags,
            format_bar: stored.show_format_bar,
            front_matter_in_editor: stored.show_frontmatter_in_editor,
            spell_check: stored.spell_check,
            vim: stored.raw_markdown_vim_mode,
            raw_live_preview: stored.raw_markdown_live_preview,
            contents: settings.ui.show_toc,
            zen: stored.zen_mode,
            width: WidthMode::from_id(stored.editor_width_mode.as_str()).unwrap_or_default(),
            mode: EditorMode::from_id(stored.default_editor_mode.as_str()).unwrap_or_default(),
        }
    }
}

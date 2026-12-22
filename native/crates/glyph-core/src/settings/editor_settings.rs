use super::options::*;
use super::parse::boolean;
use super::setting::{off, on, Setting};
use crate::themes::HeadingPaletteId;

pub const EDITOR_SHOW_COLLAPSIBLE_HEADINGS: Setting<bool> = Setting {
    key: "editor.showCollapsibleHeadings",
    search_id: Some("general-editor-collapsible-headings"),
    default: off,
    parse: boolean,
};

pub const EDITOR_SHOW_COLLAPSIBLE_LISTS: Setting<bool> = Setting {
    key: "editor.showCollapsibleLists",
    search_id: Some("general-editor-collapsible-lists"),
    default: off,
    parse: boolean,
};

pub const EDITOR_SHOW_FRONTMATTER_IN_EDITOR: Setting<bool> = Setting {
    key: "editor.showFrontmatterInEditor",
    search_id: Some("general-editor-frontmatter"),
    default: off,
    parse: boolean,
};

pub const EDITOR_SHOW_HEADING_PREFIXES: Setting<bool> = Setting {
    key: "editor.showHeadingPrefixes",
    search_id: Some("general-editor-heading-prefixes"),
    default: on,
    parse: boolean,
};

pub const EDITOR_COLORFUL_HEADINGS: Setting<bool> = Setting {
    key: "editor.colorfulHeadings",
    search_id: Some("general-editor-colorful-headings"),
    default: off,
    parse: boolean,
};

pub const EDITOR_HEADING_PALETTE_ID: Setting<HeadingPaletteId> = Setting {
    key: "editor.headingPaletteId",
    search_id: Some("general-editor-heading-palette"),
    default: HeadingPaletteId::default,
    parse: |value| value.as_str().and_then(HeadingPaletteId::parse),
};

pub const EDITOR_BEAUTIFUL_TAGS: Setting<bool> = Setting {
    key: "editor.beautifulTags",
    search_id: Some("appearance-editor-presentation-beautiful-tags"),
    default: off,
    parse: boolean,
};

pub const EDITOR_WIDTH_MODE: Setting<EditorWidthMode> = Setting {
    key: "editor.editorWidthMode",
    search_id: Some("appearance-editor-presentation-width"),
    default: EditorWidthMode::default,
    parse: |value| value.as_str().and_then(EditorWidthMode::parse),
};

pub const EDITOR_DEFAULT_EDITOR_MODE: Setting<EditorViewMode> = Setting {
    key: "editor.defaultEditorMode",
    search_id: Some("general-editor-default-mode"),
    default: EditorViewMode::default,
    parse: |value| value.as_str().and_then(EditorViewMode::parse),
};

pub const EDITOR_ENABLE_PEOPLE_MENTIONS_AS_TAGS: Setting<bool> = Setting {
    key: "editor.enablePeopleMentionsAsTags",
    search_id: Some("space-search-index-people-tags"),
    default: off,
    parse: boolean,
};

pub const EDITOR_RAW_MARKDOWN_VIM_MODE: Setting<bool> = Setting {
    key: "editor.rawMarkdownVimMode",
    search_id: Some("general-editor-vim-mode"),
    default: off,
    parse: boolean,
};

pub const EDITOR_RAW_MARKDOWN_LIVE_PREVIEW: Setting<bool> = Setting {
    key: "editor.rawMarkdownLivePreview",
    search_id: Some("general-editor-raw-live-preview"),
    default: off,
    parse: boolean,
};

pub const EDITOR_SPELL_CHECK: Setting<bool> = Setting {
    key: "editor.spellCheck",
    search_id: Some("general-editor-spell-check"),
    default: on,
    parse: boolean,
};

pub const EDITOR_SHOW_FORMAT_BAR: Setting<bool> = Setting {
    key: "editor.showFormatBar",
    search_id: Some("general-editor-format-bar"),
    default: on,
    parse: boolean,
};

pub const EDITOR_ZEN_MODE: Setting<bool> = Setting {
    key: "editor.zenMode",
    search_id: Some("general-editor-zen-mode"),
    default: off,
    parse: boolean,
};

pub const EDITOR_FOCUS_MODE: Setting<FocusMode> = Setting {
    key: "editor.focusMode",
    search_id: Some("general-editor-focus-mode"),
    default: FocusMode::default,
    parse: |value| value.as_str().and_then(FocusMode::parse),
};

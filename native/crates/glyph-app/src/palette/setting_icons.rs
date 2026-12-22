use crate::assets::IconName;

pub(super) fn setting_icon(id: &str) -> IconName {
    match id {
        "general-language" => IconName::LanguageSquareIcon,
        "general-date-format" | "space-daily-notes-folder" => IconName::Calendar03Icon,
        "general-resume-last-session" => IconName::RefreshIcon,
        "appearance-theme-mode" | "appearance-dark-theme" => IconName::Moon02Icon,
        "appearance-light-theme" => IconName::Sun01Icon,
        "appearance-translucent-app" => IconName::BrowserIcon,
        "appearance-window-frame" | "space-template-folder" => IconName::Layout01Icon,
        "typography-interface-font"
        | "typography-editor-font"
        | "typography-ui-font-size"
        | "typography-editor-font-size" => IconName::TextFontIcon,
        "typography-monospace-font" | "general-editor-frontmatter" => IconName::CodeIcon,
        "ai-features" => IconName::SparklesIcon,
        "ai-assistant-behavior-tools" => IconName::Robot01Icon,
        "space-weekly-notes" | "space-default-weekly-template" => IconName::Calendar02Icon,
        "space-monthly-notes" | "space-default-monthly-template" => IconName::Calendar01Icon,
        "space-quarterly-notes" | "space-default-quarterly-template" => IconName::Calendar04Icon,
        "space-quick-notes-folder" => IconName::StickyNote03Icon,
        "space-attachments-location" => IconName::Attachment01Icon,
        "space-search-index-status" => IconName::DatabaseSearchIcon,
        "general-editor-table-of-contents" | "general-editor-collapsible-lists" => {
            IconName::ListViewIcon
        }
        "general-editor-colorful-headings" | "general-editor-collapsible-headings" => {
            IconName::HeadingIcon
        }
        "appearance-editor-presentation-beautiful-tags" => IconName::Tag01Icon,
        "appearance-editor-presentation-width" => IconName::ArrowHorizontalIcon,
        "general-editor-spell-check" => IconName::TextCheckIcon,
        "general-editor-vim-mode" => IconName::CommandIcon,
        "appearance-layout-folio-mode" => IconName::BookOpen01Icon,
        "appearance-layout-folio-sort" | "general-file-tree-sort" => IconName::SortByUp01Icon,
        "appearance-layout-task-progress-rings" => IconName::CheckmarkSquare02Icon,
        "appearance-layout-note-side-peek" => IconName::LayoutAlignRightIcon,
        "general-file-tree-folder-counts" => IconName::Folder01Icon,
        "space-show-non-markdown-files" => IconName::File01Icon,
        "about-alpha-releases" => IconName::Megaphone01Icon,
        _ => IconName::Settings01Icon,
    }
}

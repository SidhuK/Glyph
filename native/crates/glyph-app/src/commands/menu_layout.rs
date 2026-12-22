use super::manifest::Command;

pub(super) enum Entry {
    Command(Command),
    Separator,
    TextColors,
    TextHighlights,
    RecentSpaces,
}

use Command::*;
use Entry::{Command as Run, RecentSpaces, Separator, TextColors, TextHighlights};

pub(super) const FILE: &[Entry] = &[
    Run(NewNote),
    Run(CreateFromTemplate),
    Run(OpenDailyNote),
    Run(OpenWeeklyNote),
    Run(OpenMonthlyNote),
    Run(OpenQuarterlyNote),
    Separator,
    Run(ImportFiles),
    Run(ImportFolder),
    Separator,
    Run(SaveNote),
    Run(PrintNote),
    Run(ExportNoteDocx),
    Separator,
    Run(CloseActiveTab),
];

pub(super) const MARKDOWN: &[Entry] = &[
    Run(Bold),
    Run(Italic),
    Run(Underline),
    Run(Strikethrough),
    Separator,
    Run(LinkSet),
    Run(LinkClear),
    Separator,
    Run(Heading1),
    Run(Heading2),
    Run(Heading3),
    Run(CollapseAllHeadings),
    Run(ExpandAllHeadings),
    Separator,
    Run(BulletList),
    Run(NumberedList),
    Run(TodoList),
    Separator,
    Run(Quote),
    Run(CodeBlock),
    Run(MermaidChart),
    Run(Table),
    Run(InsertImage),
    Run(Divider),
    Run(DetailsBlock),
    Separator,
    Run(CalloutInfo),
    Run(CalloutWarning),
    Run(CalloutError),
    Run(CalloutSuccess),
    Run(CalloutTip),
    Separator,
    TextColors,
    TextHighlights,
];

pub(super) const TEXT_COLORS: &[Entry] = &[
    Run(ColorGray),
    Run(ColorBrown),
    Run(ColorOrange),
    Run(ColorYellow),
    Run(ColorGreen),
    Run(ColorBlue),
    Run(ColorPurple),
    Run(ColorRed),
    Separator,
    Run(ColorClear),
];

pub(super) const TEXT_HIGHLIGHTS: &[Entry] = &[
    Run(HighlightYellow),
    Run(HighlightBlue),
    Run(HighlightGreen),
    Run(HighlightRed),
    Separator,
    Run(HighlightClear),
];

pub(super) const AI: &[Entry] = &[
    Run(ToggleAi),
    Separator,
    Run(AiAttachCurrentNote),
    Run(AiAttachAllOpenNotes),
    Separator,
    Run(OpenAiSettings),
];

pub(super) const SPACE: &[Entry] = &[
    Run(CreateSpace),
    Run(OpenSpace),
    RecentSpaces,
    Separator,
    Run(CloseSpace),
    Run(RevealSpace),
    Separator,
    Run(OpenSpaceSettings),
    Run(GitSyncNow),
    Run(OpenGitSyncSettings),
];

pub(super) const HELP: &[Entry] = &[
    Run(OpenShortcutsSettings),
    Separator,
    Run(OpenGlyphWebsite),
    Run(OpenGlyphChangelog),
    Run(OpenGlyphPrivacy),
    Run(OpenGlyphTerms),
    Separator,
    Run(OpenGlyphDiscord),
    Run(OpenGlyphGithub),
    Run(OpenGlyphX),
];

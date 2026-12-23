use std::collections::HashMap;

use gpui::{App, Entity, Global, WeakEntity, Window, WindowId};

use super::{
    NoteEditor,
    file::{is_behind, note_in_window},
};
use crate::commands::{self, Command};

pub const NOTE_COMMANDS: [Command; 8] = [
    Command::SaveNote,
    Command::CopyNoteMarkdown,
    Command::SwitchToEdit,
    Command::SwitchToPreview,
    Command::SwitchToRaw,
    Command::CollapseAllHeadings,
    Command::ExpandAllHeadings,
    Command::ToggleHeadingOrListCollapse,
];

pub const EDIT_COMMANDS: [Command; 40] = [
    Command::Bold,
    Command::Italic,
    Command::Underline,
    Command::Strikethrough,
    Command::Heading1,
    Command::Heading2,
    Command::Heading3,
    Command::BulletList,
    Command::NumberedList,
    Command::TodoList,
    Command::Quote,
    Command::CodeBlock,
    Command::MermaidChart,
    Command::Table,
    Command::InsertImage,
    Command::Divider,
    Command::DetailsBlock,
    Command::CalloutInfo,
    Command::CalloutTip,
    Command::CalloutSuccess,
    Command::CalloutWarning,
    Command::CalloutError,
    Command::LinkSet,
    Command::LinkClear,
    Command::ExtractSelectionToNote,
    Command::PasteWithoutFormatting,
    Command::ColorGray,
    Command::ColorBrown,
    Command::ColorOrange,
    Command::ColorYellow,
    Command::ColorGreen,
    Command::ColorBlue,
    Command::ColorPurple,
    Command::ColorRed,
    Command::ColorClear,
    Command::HighlightYellow,
    Command::HighlightClear,
    Command::HighlightBlue,
    Command::HighlightGreen,
    Command::HighlightRed,
];

#[derive(Default)]
struct LastFocused(HashMap<WindowId, WeakEntity<NoteEditor>>);

impl Global for LastFocused {}

pub fn note_focused(note: WeakEntity<NoteEditor>, window: &Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    let held = &mut cx.default_global::<LastFocused>().0;
    held.retain(|_, note| note.upgrade().is_some());
    held.insert(id, note);
}

pub fn target(window: &Window, cx: &App) -> Option<Entity<NoteEditor>> {
    let id = window.window_handle().window_id();
    let focused = cx.try_global::<LastFocused>();
    focused
        .and_then(|held| held.0.get(&id)?.upgrade())
        .filter(|note| !is_behind(note, cx))
        .or_else(|| note_in_window(id, cx))
        .filter(|note| note.read(cx).is_shown())
}

pub fn init(cx: &mut App) {
    for command in NOTE_COMMANDS {
        register(command, |_, _| true, cx);
    }
    for command in EDIT_COMMANDS {
        register(command, NoteEditor::can_format, cx);
    }
}

fn register(command: Command, allowed: fn(&NoteEditor, &App) -> bool, cx: &mut App) {
    commands::register_in_any_window(
        command,
        cx,
        move |window, cx| target(window, cx).is_some_and(|note| allowed(note.read(cx), cx)),
        move |window, cx| {
            if let Some(note) = target(window, cx) {
                note.update(cx, |note, cx| note.run(command, window, cx));
            }
        },
    );
}

use glyph_core::ai_chat::SelectedPassage;
use gpui::{App, SharedString, Window};

use super::{
    assistant::{Handout, PickedText, assistant},
    selection::PassageSource,
};
use crate::{
    commands::{Command, register_when},
    editor::note_in_use,
    shell::{
        Location, PanelId, ShellContext, ShellSettings, context_in, register_ask_ai,
        register_for_space_when, show_space_error,
    },
    t,
};

fn is_offered(_: &ShellContext, cx: &App) -> bool {
    let settings = ShellSettings::get(cx);
    settings.ai_enabled && !settings.zen
}

fn show(context: &ShellContext, cx: &mut App) {
    context.layout.update(cx, |layout, cx| {
        layout.open_panel(Some(PanelId::Assistant), cx);
    });
}

fn hand(context: &ShellContext, handout: Handout, cx: &mut App) {
    assistant(context, cx).update(cx, |assistant, cx| assistant.hand(handout, cx));
    show(context, cx);
}

fn is_note(path: &str) -> bool {
    glyph_core::rel_path::is_markdown_path(path)
}

fn attach_current_note(context: &ShellContext, window: &mut Window, cx: &mut App) {
    match context.open_path(cx).filter(|path| is_note(path)) {
        Some(path) => hand(context, Handout::Files(vec![path.into()]), cx),
        None => show_space_error(t!("ai.context.noOpenNote"), window, cx),
    }
}

fn attach_open_notes(context: &ShellContext, window: &mut Window, cx: &mut App) {
    let tabs = context.navigation.read(cx).tabs();
    let paths: Vec<SharedString> = tabs
        .open_note_paths()
        .into_iter()
        .map(|path| path.to_owned().into())
        .collect();
    if paths.is_empty() {
        return show_space_error(t!("ai.context.noOpenNotes"), window, cx);
    }
    hand(context, Handout::Files(paths), cx);
}

fn pick_selection(window: &mut Window, cx: &mut App) {
    let Some(context) = context_in(window, cx) else {
        return;
    };
    let picked = note_in_use(window, cx).and_then(|note| {
        let passage = note.read(cx).selected_passage(cx)?;
        let label = note.read(cx).space(cx)?.path().to_owned();
        Some(PickedText {
            passage: SelectedPassage {
                label,
                text: passage.text.clone(),
            },
            source: PassageSource {
                note: note.downgrade(),
                passage,
            },
        })
    });
    match picked {
        Some(picked) => hand(&context, Handout::Selection(picked), cx),
        None => show_space_error(t!("editor:selectionAi.noSelection"), window, cx),
    }
}

pub fn has_note(location: Option<&Location>) -> bool {
    location
        .and_then(Location::file)
        .is_some_and(|path| is_note(path))
}

pub fn init(cx: &mut App) {
    register_for_space_when(Command::ToggleAi, cx, is_offered, |context, _, cx| {
        context.layout.update(cx, |layout, cx| {
            layout.toggle_panel(PanelId::Assistant, cx);
        });
    });
    register_for_space_when(
        Command::AiAttachCurrentNote,
        cx,
        is_offered,
        attach_current_note,
    );
    register_for_space_when(
        Command::AiAttachAllOpenNotes,
        cx,
        is_offered,
        attach_open_notes,
    );
    register_when(
        Command::AiSelectionToContext,
        cx,
        |window, cx| context_in(window, cx).is_some_and(|context| is_offered(&context, cx)),
        pick_selection,
    );
    register_ask_ai(cx, |context, prompt, _, cx| {
        hand(context, Handout::Prompt(prompt.to_owned().into()), cx);
    });
}

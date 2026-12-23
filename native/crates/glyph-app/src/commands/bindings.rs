use std::{
    collections::{HashMap, HashSet},
    rc::Rc,
};

use gpui::{App, Global, KeyBinding, KeyBindingContextPredicate};

use super::{
    CloseWindow, Command, Hide, HideOthers, Minimize, Quit, RunCommand, Shortcut,
    manifest::{COMMANDS, CommandContext, CommandInfo},
};

pub const SPACE_CONTEXT: &str = "GlyphSpace";
pub const EDITOR_CONTEXT: &str = "GlyphNote";
pub const EDITABLE_CONTEXTS: [&str; 2] = ["Input", "GlyphEditable"];

pub const MODAL_CONTEXTS: [&str; 3] = ["CommandPalette", "SettingsDialog", "CommunityInvite"];

pub const LOCKED_CONTEXT: &str = "GlyphLocked";

pub type ShortcutOverrides = HashMap<Command, Option<Shortcut>>;

#[derive(Default)]
struct ActiveShortcuts(ShortcutOverrides);

impl Global for ActiveShortcuts {}

#[derive(Default)]
struct HeldBySystem(HashSet<Command>);

impl Global for HeldBySystem {}

pub(super) fn keep_from_windows(commands: HashSet<Command>, cx: &mut App) {
    if cx.default_global::<HeldBySystem>().0 == commands {
        return;
    }
    cx.set_global(HeldBySystem(commands));
    let overrides = cx.global::<ActiveShortcuts>().0.clone();
    set(overrides, cx);
}

pub(super) fn init(overrides: ShortcutOverrides, cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new("cmd-q", Quit, None),
        KeyBinding::new("cmd-h", Hide, None),
        KeyBinding::new("cmd-alt-h", HideOthers, None),
        KeyBinding::new("cmd-m", Minimize, None),
        KeyBinding::new("cmd-w", CloseWindow, None),
    ]);
    set(overrides, cx);
}

pub(super) fn set(overrides: ShortcutOverrides, cx: &mut App) {
    cx.set_global(ActiveShortcuts(overrides));
    let keymap = cx.key_bindings();
    let others: Vec<KeyBinding> = keymap
        .borrow()
        .bindings()
        .filter(|binding| !binding.action().as_any().is::<RunCommand>())
        .cloned()
        .collect();
    let is_held = |command| {
        let held = cx.try_global::<HeldBySystem>();
        held.is_some_and(|held| held.0.contains(&command))
    };
    let commands: Vec<KeyBinding> = COMMANDS
        .iter()
        .filter(|info| !is_held(info.command))
        .flat_map(|info| command_bindings(info, cx))
        .collect();
    cx.clear_key_bindings();
    cx.bind_keys(others);
    cx.bind_keys(commands);
}

pub(super) fn shortcut_for(command: Command, cx: &App) -> Option<Shortcut> {
    match cx.global::<ActiveShortcuts>().0.get(&command) {
        Some(shortcut) => shortcut.clone(),
        None => command.info().default_shortcut.map(Shortcut::from),
    }
}

fn command_bindings(info: &CommandInfo, cx: &App) -> Vec<KeyBinding> {
    let Some(shortcut) = shortcut_for(info.command, cx) else {
        return Vec::new();
    };
    let predicate = predicate(info).map(Rc::new);
    let keystrokes = shortcut.keystrokes().into_iter();
    keystrokes
        .filter_map(|keystroke| {
            let action = Box::new(RunCommand(info.command));
            KeyBinding::load(&keystroke, action, predicate.clone(), false, None, cx)
                .inspect_err(|error| tracing::warn!(%error, info.id, "unusable shortcut"))
                .ok()
        })
        .collect()
}

fn opens_palette(command: Command) -> bool {
    matches!(
        command,
        Command::OpenCommandPalette | Command::OpenSearchPalette
    )
}

fn anywhere(contexts: &str) -> String {
    format!("!!({contexts})")
}

fn place(info: &CommandInfo) -> Option<String> {
    match info.command {
        Command::CloseActiveTab => return Some(format!("!{LOCKED_CONTEXT}")),
        Command::PasteWithoutFormatting => return Some(EDITOR_CONTEXT.to_owned()),
        _ => {}
    }
    match info.context {
        CommandContext::Global => None,
        CommandContext::Space if info.allow_in_editable => Some(anywhere(SPACE_CONTEXT)),
        CommandContext::Space => Some(SPACE_CONTEXT.to_owned()),
        CommandContext::Editor => Some(anywhere(&format!("{SPACE_CONTEXT} || {EDITOR_CONTEXT}"))),
    }
}

fn predicate(info: &CommandInfo) -> Option<KeyBindingContextPredicate> {
    let is_in_menu = info.menu_id.is_some();
    let works_while_typing = info.allow_in_editable || is_in_menu || opens_palette(info.command);
    let modals = MODAL_CONTEXTS.iter().filter(|_| !is_in_menu);
    let fields = EDITABLE_CONTEXTS.iter().filter(|_| !works_while_typing);
    let exclusions = modals.chain(fields).map(|context| format!("!{context}"));
    let conditions: Vec<String> = place(info).into_iter().chain(exclusions).collect();
    if conditions.is_empty() {
        return None;
    }
    let source = conditions.join(" && ");
    Some(KeyBindingContextPredicate::parse(&source).expect("command contexts are valid"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn shortcuts_work_where_the_command_can_run() {
        let depth = |command: Command, places: &[&str]| {
            let places = places.iter().map(|place| (*place).try_into().unwrap());
            let places: Vec<gpui::KeyContext> = places.collect();
            let predicate = predicate(command.info());
            predicate.map_or(Some(places.len()), |predicate| predicate.depth_of(&places))
        };
        let field = [SPACE_CONTEXT, "Input"];
        assert_eq!(depth(Command::OpenCommandPalette, &field), Some(2));
        assert_eq!(depth(Command::OpenSearchPalette, &field), Some(2));
        assert_eq!(depth(Command::GoBackNote, &field), Some(2));
        assert_eq!(depth(Command::ToggleNoteInfoSidebar, &field), Some(2));
        assert_eq!(depth(Command::CloseActiveTab, &field), Some(2));
        assert_eq!(depth(Command::ToggleSidebar, &field), None);
        assert_eq!(depth(Command::PasteWithoutFormatting, &field), None);
        let note = [SPACE_CONTEXT, EDITOR_CONTEXT, "Editor"];
        assert_eq!(depth(Command::ActivateTab1, &note), Some(1));
        assert_eq!(depth(Command::PasteWithoutFormatting, &note), Some(2));
        assert_eq!(
            depth(Command::OpenCommandPalette, &["SettingsDialog"]),
            None
        );
        assert_eq!(depth(Command::GoBackNote, &["Root"]), None);
        assert_eq!(depth(Command::CloseActiveTab, &[LOCKED_CONTEXT]), None);
        let palette = ["CommandPalette", "Input"];
        assert_eq!(depth(Command::OpenSettings, &palette), Some(2));
    }

    #[gpui::test]
    fn overrides_replace_and_remove_shortcuts(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            crate::commands::init(ShortcutOverrides::new(), cx);
            let bound = |cx: &App, command| {
                let action = RunCommand(command);
                let keymap = cx.key_bindings();
                keymap.borrow().bindings_for_action(&action).count()
            };
            assert_eq!(bound(cx, Command::NewNote), 1);
            assert_eq!(bound(cx, Command::Bold), 0);
            let custom = Shortcut {
                meta: true,
                ctrl: false,
                alt: false,
                shift: false,
                key: "b".into(),
            };
            let overrides =
                HashMap::from([(Command::NewNote, None), (Command::Bold, Some(custom))]);
            crate::commands::set_shortcuts(overrides, cx);
            assert_eq!(bound(cx, Command::NewNote), 0);
            assert_eq!(bound(cx, Command::Bold), 1);
            assert_eq!(bound(cx, Command::OpenSettings), 1);
            let quit = cx.key_bindings();
            assert_eq!(quit.borrow().bindings_for_action(&Quit).count(), 1);
        });
    }
}

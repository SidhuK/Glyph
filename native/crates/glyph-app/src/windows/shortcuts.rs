use std::{collections::HashMap, rc::Rc};

use futures::{StreamExt as _, channel::mpsc::unbounded};
use gpui::{App, Global};

use super::{WindowRole, quick_note, quick_search};
use crate::{
    commands::{Command, Shortcut, keep_from_windows, shortcut_for},
    licensing::License,
    platform::{ShortcutRefusal, SystemShortcuts, system_shortcuts},
    t,
    ui::Toast,
};

const GLOBAL_COMMANDS: [Command; 2] = [Command::OpenQuickNote, Command::OpenQuickSearch];
const REFUSED_KEY: &str = "glyph-global-shortcut";

struct Registered {
    shortcut: Shortcut,
    id: u32,
}

struct GlobalKeys {
    system: Rc<dyn SystemShortcuts>,
    registered: HashMap<Command, Registered>,
    refused: HashMap<Command, (Shortcut, ShortcutRefusal)>,
}

impl Global for GlobalKeys {}

pub(super) fn init(cx: &mut App) {
    let (presses, mut pressed) = unbounded();
    let system = system_shortcuts(Box::new(move |id| {
        if let Err(error) = presses.unbounded_send(id) {
            tracing::error!(%error, "a global shortcut was pressed after Glyph stopped");
        }
    }));
    cx.spawn(async move |cx| {
        while let Some(id) = pressed.next().await {
            cx.update(|cx| press(id, cx));
        }
    })
    .detach();
    use_shortcuts_of(system, cx);
    cx.observe_global::<License>(follow_shortcuts).detach();
}

pub(super) fn use_shortcuts_of(system: Rc<dyn SystemShortcuts>, cx: &mut App) {
    cx.set_global(GlobalKeys {
        system,
        registered: HashMap::new(),
        refused: HashMap::new(),
    });
}

pub(super) fn press(id: u32, cx: &mut App) {
    let keys = cx.global::<GlobalKeys>().registered.iter();
    let command = keys
        .filter(|(_, registered)| registered.id == id)
        .map(|(command, _)| *command)
        .next();
    match command {
        Some(Command::OpenQuickNote) => quick_note::show(cx),
        Some(Command::OpenQuickSearch) => quick_search::toggle(cx),
        _ => {}
    }
}

pub fn shortcut_refusal(command: Command, cx: &App) -> Option<ShortcutRefusal> {
    let keys = cx.try_global::<GlobalKeys>()?;
    keys.refused
        .get(&command)
        .map(|(_, refusal)| refusal.clone())
}

pub fn follow_shortcuts(cx: &mut App) {
    if !cx.has_global::<GlobalKeys>() {
        return;
    }
    let license = License::get(cx);
    let is_ready = !license.is_locked() && !license.is_loading();
    for command in GLOBAL_COMMANDS {
        let wanted = shortcut_for(command, cx).filter(|_| is_ready);
        follow(command, wanted, cx);
    }
    let registered = cx.global::<GlobalKeys>().registered.keys().copied();
    let registered = registered.collect();
    keep_from_windows(registered, cx);
}

fn follow(command: Command, wanted: Option<Shortcut>, cx: &mut App) {
    let keys = cx.global_mut::<GlobalKeys>();
    let current = keys.registered.get(&command).map(|held| &held.shortcut);
    if current == wanted.as_ref() {
        keys.refused.remove(&command);
        return;
    }
    let added = match &wanted {
        None => None,
        Some(shortcut) => {
            let known = keys.refused.get(&command).map(|(refused, _)| refused);
            if known == Some(shortcut) {
                return;
            }
            match keys.system.register(shortcut) {
                Ok(id) => Some(Registered {
                    shortcut: shortcut.clone(),
                    id,
                }),
                Err(refusal) => {
                    let refused = (shortcut.clone(), refusal.clone());
                    keys.refused.insert(command, refused);
                    return report(command, &refusal, cx);
                }
            }
        }
    };
    keys.refused.remove(&command);
    let replaced = match added {
        Some(added) => keys.registered.insert(command, added),
        None => keys.registered.remove(&command),
    };
    if let Some(replaced) = replaced
        && let Err(error) = keys.system.unregister(&replaced.shortcut)
    {
        tracing::error!(%error, "a replaced global shortcut still works");
    }
}

fn report(command: Command, refusal: &ShortcutRefusal, cx: &mut App) {
    tracing::warn!(%refusal, command = command.id(), "a global shortcut is not registered");
    if *refusal == ShortcutRefusal::OnlyOnMac {
        return;
    }
    let Some(window) = super::open::window_with(&WindowRole::Main, cx) else {
        return;
    };
    cx.defer(move |cx| {
        let shown = window.update(cx, |_, window, cx| {
            Toast::error(refusal_text(command, cx))
                .key(REFUSED_KEY)
                .show(window, cx);
        });
        if let Err(error) = shown {
            tracing::warn!(%error, "the main window closed before an error was shown");
        }
    });
}

pub fn refusal_text(command: Command, cx: &App) -> gpui::SharedString {
    let label = command.label();
    match shortcut_refusal(command, cx) {
        Some(ShortcutRefusal::OnlyOnMac) => t!("windows.shortcutOnlyOnMac"),
        _ => t!("windows.shortcutTaken", action = label),
    }
}

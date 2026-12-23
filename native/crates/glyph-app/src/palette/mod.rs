mod catalog;
mod command_icons;
mod details;
mod footer;
mod keys;
mod list;
mod preview;
mod quick;
mod row;
mod run;
mod save_search;
mod search_bar;
mod secret;
mod setting_editor;
mod setting_icons;
mod sources;
mod state;
mod step_view;
#[cfg(test)]
mod tests;
mod text;
mod view;

use std::collections::HashMap;

use glyph_core::tag_refactor::presentation::TagRefactorAction;
use gpui::{App, AppContext as _, Global, WeakEntity, Window, WindowId};

pub use quick::{PaletteDismissed, quick_search};
pub use state::Palette;

use crate::{
    commands::{Command, register},
    shell::{ShellContext, ShellSettings, register_for_space, register_for_space_when, shell_in},
    ui::open_sheet,
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteLaunch {
    Commands,
    Search,
    QuickSearch,
    Move(String),
    PickTag(TagRefactorAction),
}

#[derive(Default)]
struct OpenPalettes(HashMap<WindowId, WeakEntity<Palette>>);

impl Global for OpenPalettes {}

const TAG_COMMANDS: [(Command, TagRefactorAction); 3] = [
    (Command::RenameTag, TagRefactorAction::Rename),
    (Command::MergeTag, TagRefactorAction::Merge),
    (Command::DeleteTag, TagRefactorAction::Delete),
];

fn context_in(window: &Window, cx: &App) -> Option<ShellContext> {
    shell_in(window, cx)?.read(cx).context().cloned()
}

fn open_here(launch: PaletteLaunch, window: &mut Window, cx: &mut App) {
    let context = context_in(window, cx);
    open_palette(context, launch, "", window, cx);
}

pub fn init(cx: &mut App) {
    cx.set_global(OpenPalettes::default());
    cx.on_window_closed(|cx, id| {
        cx.global_mut::<OpenPalettes>().0.remove(&id);
    })
    .detach();
    register(Command::OpenCommandPalette, cx, |window, cx| {
        open_here(PaletteLaunch::Commands, window, cx);
    });
    register(Command::OpenSearchPalette, cx, |window, cx| {
        let launch = if context_in(window, cx).is_some() {
            PaletteLaunch::Search
        } else {
            PaletteLaunch::Commands
        };
        open_here(launch, window, cx);
    });
    register_for_space(Command::QuickOpen, cx, |_, window, cx| {
        open_here(PaletteLaunch::Search, window, cx);
    });
    register_for_space_when(
        Command::MoveActiveFile,
        cx,
        |context, cx| context.open_path(cx).is_some(),
        |context, window, cx| {
            if let Some(path) = context.open_path(cx) {
                let context = Some(context.clone());
                open_palette(context, PaletteLaunch::Move(path), "", window, cx);
            }
        },
    );
    for (command, action) in TAG_COMMANDS {
        register_for_space_when(
            command,
            cx,
            |context, cx| {
                let tags = context.tags.read(cx);
                !tags.tags().is_empty() && !tags.is_refactoring()
            },
            move |context, window, cx| {
                let context = Some(context.clone());
                open_palette(context, PaletteLaunch::PickTag(action), "", window, cx);
            },
        );
    }
}

#[cfg(debug_assertions)]
pub fn offered_commands(window: &Window, cx: &App) -> Vec<String> {
    let context = context_in(window, cx);
    let entries = catalog::entries(context.as_ref(), window, cx);
    let describe = |entry: catalog::Entry| {
        let keys = entry.runs().and_then(|run| catalog::shortcut_keys(run, cx));
        let (id, label) = (&entry.item.id, &entry.item.label);
        format!("{id}={label}={}", keys.unwrap_or_default())
    };
    entries.into_iter().map(describe).collect()
}

pub fn palette_in(window: &Window, cx: &App) -> Option<gpui::Entity<Palette>> {
    let id = window.window_handle().window_id();
    let palette = cx.global::<OpenPalettes>().0.get(&id)?.upgrade()?;
    (!palette.read(cx).is_closed).then_some(palette)
}

pub fn open_palette(
    context: Option<ShellContext>,
    launch: PaletteLaunch,
    query: &str,
    window: &mut Window,
    cx: &mut App,
) {
    if ShellSettings::get(cx).zen {
        return;
    }
    if let Some(open) = palette_in(window, cx) {
        open.update(cx, |palette, cx| palette.close(window, cx));
    }
    let entries = match (&launch, &context) {
        (PaletteLaunch::PickTag(action), Some(context)) => {
            catalog::tag_entries(*action, context, cx)
        }
        _ => catalog::entries(context.as_ref(), window, cx),
    };
    let palette = cx.new(|cx| Palette::new(context, launch, query, entries, window, cx));
    let id = window.window_handle().window_id();
    let palettes = &mut cx.global_mut::<OpenPalettes>().0;
    palettes.insert(id, palette.downgrade());
    let (framed, closing) = (palette.clone(), palette.downgrade());
    let dialog = open_sheet(
        &palette,
        window,
        cx,
        move |window, cx| framed.read(cx).frame(window, cx),
        move |window, cx| {
            if let Some(palette) = closing.upgrade() {
                palette.update(cx, |palette, cx| palette.close(window, cx));
            }
        },
    );
    palette.update(cx, |palette, cx| {
        palette.dialog = Some(dialog);
        palette.focus_input(window, cx);
    });
}

pub fn search_for(context: &ShellContext, query: &str, window: &mut Window, cx: &mut App) {
    open_palette(
        Some(context.clone()),
        PaletteLaunch::Search,
        query,
        window,
        cx,
    );
}

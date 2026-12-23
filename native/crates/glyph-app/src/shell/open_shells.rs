use std::collections::HashMap;

use gpui::{App, Entity, Global, SharedString, WeakEntity, Window, WindowId};

use super::{Shell, ShellContext};
use crate::windows::main_window;

struct OpenShell {
    shell: WeakEntity<Shell>,
    space: Option<SharedString>,
}

#[derive(Default)]
struct OpenShells(HashMap<WindowId, OpenShell>);

impl Global for OpenShells {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(OpenShells::default());
    cx.on_window_closed(|cx, id| {
        cx.global_mut::<OpenShells>().0.remove(&id);
    })
    .detach();
}

pub(super) fn remember_shell(window: &Window, shell: WeakEntity<Shell>, cx: &mut App) {
    let id = window.window_handle().window_id();
    let shells = &mut cx.global_mut::<OpenShells>().0;
    shells.insert(id, OpenShell { shell, space: None });
}

pub(super) fn remember_space(window: &Window, space: Option<SharedString>, cx: &mut App) {
    let id = window.window_handle().window_id();
    if let Some(open) = cx.global_mut::<OpenShells>().0.get_mut(&id) {
        open.space = space;
    }
}

pub fn open_space_paths(cx: &App) -> Vec<SharedString> {
    let shells = cx.global::<OpenShells>().0.values();
    shells.filter_map(|open| open.space.clone()).collect()
}

pub(super) fn focus_space(path: &str, cx: &mut App) -> bool {
    let mut shells = cx.global::<OpenShells>().0.iter();
    let shows = |open: &OpenShell| open.space.as_ref().is_some_and(|space| space == path);
    let Some(id) = shells.find(|(_, open)| shows(open)).map(|(id, _)| *id) else {
        return false;
    };
    cx.defer(move |cx| {
        let window = cx
            .windows()
            .into_iter()
            .find(|window| window.window_id() == id);
        let shown = window.map(|window| window.update(cx, |_, window, _| window.activate_window()));
        if let Some(Err(error)) = shown {
            tracing::warn!(%error, "the window with that space closed");
        }
    });
    true
}

pub fn shell_in(window: &Window, cx: &App) -> Option<Entity<Shell>> {
    let shells = cx.global::<OpenShells>();
    let open = shells.0.get(&window.window_handle().window_id())?;
    open.shell.upgrade()
}

pub fn main_shell(cx: &App) -> Option<Entity<Shell>> {
    let window = main_window(cx)?;
    let shells = cx.global::<OpenShells>();
    shells.0.get(&window.window_id())?.shell.upgrade()
}

pub fn main_context(cx: &App) -> Option<ShellContext> {
    main_shell(cx)?.read(cx).context().cloned()
}

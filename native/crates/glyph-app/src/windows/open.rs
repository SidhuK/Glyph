use std::{collections::HashMap, rc::Rc};

use futures::{FutureExt as _, future::Shared};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Entity, Global, Render, SharedString, Task, Window,
    WindowBounds, WindowId, WindowOptions,
};
use gpui_base::Root;

use crate::{
    platform::{hide_window, place_window, show_window},
    ui::Toast,
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum WindowRole {
    Main,
    QuickNote,
    QuickSearch,
    Note(SharedString),
}

type OnRefused = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub type OpeningWindow = Shared<Task<Option<AnyWindowHandle>>>;

struct OpenWindow {
    handle: AnyWindowHandle,
    role: WindowRole,
    is_hidden: bool,
    on_refused: Option<OnRefused>,
}

#[derive(Default)]
struct OpenWindows {
    shown: HashMap<WindowId, OpenWindow>,
    opening: HashMap<WindowRole, OpeningWindow>,
}

impl Global for OpenWindows {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(OpenWindows::default());
    cx.on_window_closed(|cx, id| {
        cx.global_mut::<OpenWindows>().shown.remove(&id);
        super::closing::quit_without_windows(cx);
    })
    .detach();
}

fn remember_window(window: &Window, role: WindowRole, cx: &mut App) {
    let handle = window.window_handle();
    let open = OpenWindow {
        handle,
        role,
        is_hidden: false,
        on_refused: None,
    };
    let windows = &mut cx.global_mut::<OpenWindows>().shown;
    windows.insert(handle.window_id(), open);
}

pub fn open_window<V: Render>(
    role: WindowRole,
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) -> OpeningWindow {
    if let Some(open) = window_with(&role, cx) {
        return Task::ready(Some(open)).shared();
    }
    if let Some(opening) = cx.global::<OpenWindows>().opening.get(&role) {
        return opening.clone();
    }
    let known = role.clone();
    let wanted = options.window_bounds;
    let window = cx.open_window(options, move |window, cx| {
        remember_window(window, known, cx);
        let view = build(window, cx);
        cx.new(|cx| Root::new(view, window, cx))
    });
    let opened = role.clone();
    let opening = cx.spawn(async move |cx| {
        let window = window.await;
        cx.update(|cx| cx.global_mut::<OpenWindows>().opening.remove(&opened));
        if let (Ok(window), Some(WindowBounds::Windowed(bounds))) = (&window, wanted)
            && cfg!(target_os = "linux")
            && let Err(error) = window.update(cx, |_, window, _| place_window(window, bounds))
        {
            tracing::debug!(%error, "the window closed before it was placed");
        }
        window
            .inspect_err(|error| tracing::error!(%error, "could not open a window"))
            .ok()
            .map(Into::into)
    });
    let opening = opening.shared();
    let windows = cx.global_mut::<OpenWindows>();
    windows.opening.insert(role, opening.clone());
    opening
}

pub fn role_of(window: WindowId, cx: &App) -> Option<WindowRole> {
    let windows = cx.try_global::<OpenWindows>()?;
    windows.shown.get(&window).map(|open| open.role.clone())
}

pub fn is_hidden(window: WindowId, cx: &App) -> bool {
    let windows = cx.try_global::<OpenWindows>();
    windows.is_some_and(|windows| {
        windows
            .shown
            .get(&window)
            .is_some_and(|open| open.is_hidden)
    })
}

pub fn window_with(role: &WindowRole, cx: &App) -> Option<AnyWindowHandle> {
    let mut windows = cx.try_global::<OpenWindows>()?.shown.values();
    let open = windows.find(|open| open.role == *role)?;
    Some(open.handle)
}

pub fn change_role(window: &Window, role: WindowRole, cx: &mut App) {
    let id = window.window_handle().window_id();
    if let Some(open) = cx.global_mut::<OpenWindows>().shown.get_mut(&id) {
        open.role = role;
    }
}

pub fn on_close_refused(
    window: &Window,
    cx: &mut App,
    refused: impl Fn(String, &mut Window, &mut App) + 'static,
) {
    let id = window.window_handle().window_id();
    if let Some(open) = cx.global_mut::<OpenWindows>().shown.get_mut(&id) {
        open.on_refused = Some(Rc::new(refused));
    }
}

pub(super) fn close_refusal(window: WindowId, cx: &App) -> Option<OnRefused> {
    let windows = &cx.global::<OpenWindows>().shown;
    windows.get(&window)?.on_refused.clone()
}

fn set_hidden(window: WindowId, is_hidden: bool, cx: &mut App) {
    if let Some(open) = cx.global_mut::<OpenWindows>().shown.get_mut(&window) {
        open.is_hidden = is_hidden;
    }
}

pub fn hide(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if is_hidden(id, cx) {
        return;
    }
    if let Err(error) = hide_window(window) {
        tracing::error!(%error, "a window could not be hidden");
        Toast::error(crate::t!("windows.hideFailed"))
            .description(error)
            .show(window, cx);
        return;
    }
    set_hidden(id, true, cx);
    super::closing::quit_without_windows(cx);
}

pub fn reveal(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if is_hidden(id, cx) {
        if let Err(error) = show_window(window) {
            tracing::error!(%error, "a hidden window could not be shown");
        }
        set_hidden(id, false, cx);
        window.refresh();
    }
    window.activate_window();
    cx.activate(true);
}

pub fn reveal_later(handle: AnyWindowHandle, cx: &mut App) {
    cx.defer(move |cx| {
        if let Err(error) = handle.update(cx, |_, window, cx| reveal(window, cx)) {
            tracing::warn!(%error, "the window closed before it was shown");
        }
    });
}

pub fn accepts_every_command(window: WindowId, cx: &App) -> bool {
    matches!(role_of(window, cx), None | Some(WindowRole::Main))
}

#[cfg(test)]
pub(super) fn roles(cx: &App) -> Vec<WindowRole> {
    let windows = cx.global::<OpenWindows>().shown.values();
    windows.map(|open| open.role.clone()).collect()
}

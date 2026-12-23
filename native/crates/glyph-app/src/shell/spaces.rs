use std::path::{Path, PathBuf};

use glyph_core::api::{
    EnteredSpace, SpaceEntry, initial_space_resolve, registered_space_remove, space_close,
    space_enter,
};
use gpui::{
    App, AppContext as _, Context, PathPromptOptions, SharedString, Task, TaskExt as _, Window,
};

use super::{Shell, open_shells::focus_space, shell_in};
use crate::{
    app::{apply_settings, core, saves_in, show_recent_spaces},
    t,
    ui::Toast,
    windows::in_main_window,
};

const SPACE_ERROR: &str = "glyph-space-error";
const LABEL: &str = glyph_core::windows::MAIN_WINDOW_LABEL;

pub fn show_space_error(error: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    let error = error.into();
    tracing::error!(%error, "space error");
    Toast::error(error).key(SPACE_ERROR).show(window, cx);
}

pub fn open_space(path: &Path, window: &mut Window, cx: &mut App) {
    match shell_in(window, cx) {
        Some(shell) => shell.update(cx, |shell, cx| {
            shell.enter_space(path, SpaceEntry::Open, window, cx)
        }),
        None => {
            let path = PathBuf::from(path);
            in_main_window(cx, move |window, cx| open_space(&path, window, cx));
        }
    }
}

pub fn choose_space(entry: SpaceEntry, window: &mut Window, cx: &mut App) {
    let Some(shell) = shell_in(window, cx) else {
        return in_main_window(cx, move |window, cx| choose_space(entry, window, cx));
    };
    let choice = cx.prompt_for_paths(PathPromptOptions {
        files: false,
        directories: true,
        multiple: false,
        prompt: Some("Select a space folder".into()),
    });
    shell.update(cx, |shell, cx| shell.set_opening(true, cx));
    window
        .spawn(cx, async move |cx| {
            let choice = choice.await;
            let shown = cx.update(|window, cx| {
                shell.update(cx, |shell, cx| {
                    shell.set_opening(false, cx);
                    let failure = match choice {
                        Ok(Ok(paths)) => {
                            if let Some(path) = paths.iter().flatten().next() {
                                shell.enter_space(path, entry, window, cx);
                            }
                            return;
                        }
                        Ok(Err(error)) => error.to_string(),
                        Err(error) => error.to_string(),
                    };
                    show_space_error(failure, window, cx);
                });
            });
            if let Err(error) = shown {
                tracing::warn!(%error, "the window closed while choosing a folder");
            }
        })
        .detach();
}

impl Shell {
    pub fn start(&mut self, space: Option<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(space) = space {
            return self.enter_space(&space, SpaceEntry::Open, window, cx);
        }
        let core = core(cx).clone();
        let resolved = cx.background_spawn(async move { initial_space_resolve(&core, LABEL) });
        self.set_opening(true, cx);
        cx.spawn_in(window, async move |shell, cx| {
            let initial = resolved.await;
            shell.update_in(cx, |shell, window, cx| {
                shell.set_opening(false, cx);
                cx.defer(|cx| apply_settings(initial.settings, cx));
                match initial.space {
                    Ok(Some(space)) => shell.show_space(space, window, cx),
                    Ok(None) => {}
                    Err(error) => show_space_error(error, window, cx),
                }
            })
        })
        .detach_and_log_err(cx);
    }

    pub fn enter_space(
        &mut self,
        path: &Path,
        entry: SpaceEntry,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let path = path.to_string_lossy().into_owned();
        if self.is_opening() || focus_space(&path, cx) {
            return;
        }
        self.set_opening(true, cx);
        let core = core(cx).clone();
        self.after_saving(
            window,
            cx,
            move |cx| cx.background_spawn(async move { space_enter(&core, LABEL, &path, entry) }),
            |shell, entered: EnteredSpace, window, cx| {
                cx.defer(|cx| apply_settings(entered.settings, cx));
                shell.show_space(entered.space, window, cx);
            },
        );
    }

    pub fn leave_space(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(space) = self.context().map(|context| context.space.clone()) else {
            return;
        };
        let core = core(cx).clone();
        self.after_saving(
            window,
            cx,
            move |cx| {
                cx.background_spawn(async move {
                    space_close(&core, LABEL)?;
                    registered_space_remove(&core, &space)
                })
            },
            |shell, (), window, cx| {
                shell.clear_space(window, cx);
                shell.follow_note_in_menu(cx);
                cx.defer(show_recent_spaces);
            },
        );
    }

    fn after_saving<T: 'static>(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
        work: impl FnOnce(&mut App) -> Task<Result<T, String>> + 'static,
        done: impl FnOnce(&mut Self, T, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let saved = saves_in(window, cx).flush(cx);
        cx.spawn_in(window, async move |shell, cx| {
            let result = match saved.await {
                Ok(()) => cx.update(|_, cx| work(cx))?.await,
                Err(error) => {
                    tracing::error!(%error, "the space could not be saved before leaving it");
                    Err(t!("workspace.switchSaveFailed").to_string())
                }
            };
            shell.update_in(cx, |shell, window, cx| {
                shell.set_opening(false, cx);
                match result {
                    Ok(result) => done(shell, result, window, cx),
                    Err(error) => show_space_error(error, window, cx),
                }
            })
        })
        .detach_and_log_err(cx);
    }
}

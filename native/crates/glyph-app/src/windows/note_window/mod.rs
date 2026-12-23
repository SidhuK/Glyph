mod follow;
mod header;
mod status;
mod target;
#[cfg(test)]
mod tests;
mod view;

use std::path::PathBuf;

use gpui::{
    App, AppContext as _, Bounds, Pixels, Size, Task, TaskExt as _, WindowBounds, px, size,
};

pub use target::NoteTarget;
pub use view::NoteWindow;

use super::{
    WindowRole, follow_backdrop, in_main_window, open_window, reveal_later, window_backdrop,
};
use crate::{
    app::core,
    platform::window_options,
    shell::{ShellContext, register_note_window},
    t,
    ui::report_error,
};

const SIZE: Size<Pixels> = size(px(820.), px(720.));
const SMALLEST: Size<Pixels> = size(px(680.), px(360.));

pub fn init(cx: &mut App) {
    register_note_window(cx, |context, path, _, cx| {
        open_space_note(context, path, cx)
    });
}

fn open_space_note(context: &ShellContext, path: &str, cx: &mut App) {
    let path = path.to_owned();
    let saved = context.saves.flush(cx);
    let context = context.clone();
    let target = cx.spawn(async move |cx| {
        saved.await?;
        cx.update(|cx| {
            context.run(cx, move |core, window| {
                NoteTarget::in_space(core, window, &path)
            })
        })
        .await
    });
    open_when_found(target, cx);
}

pub fn open_note_file(path: PathBuf, cx: &mut App) {
    let core = core(cx).clone();
    let target = cx.background_spawn(async move { NoteTarget::outside(&core, path) });
    open_when_found(target, cx);
}

fn open_when_found(target: Task<Result<NoteTarget, String>>, cx: &mut App) {
    cx.spawn(async move |cx| {
        let target = target.await;
        let failure = match target {
            Ok(target) => match cx.update(|cx| open(target, cx)).await {
                Some(window) => {
                    cx.update(|cx| reveal_later(window, cx));
                    return anyhow::Ok(());
                }
                None => t!("windows.openFailed").to_string(),
            },
            Err(error) => error,
        };
        cx.update(|cx| {
            in_main_window(cx, move |window, cx| {
                report_error(t!("windows.openFailed"), &failure, window, cx);
            });
        });
        Ok(())
    })
    .detach_and_log_err(cx);
}

fn open(target: NoteTarget, cx: &mut App) -> super::OpeningWindow {
    let mut options = window_options(
        target.window_title(),
        (SIZE, SMALLEST),
        window_backdrop(cx).appearance(),
        cx,
    );
    options.window_bounds = Some(WindowBounds::Windowed(Bounds::centered(None, SIZE, cx)));
    let role = WindowRole::Note(target.label.clone());
    open_window(role, options, cx, move |window, cx| {
        window.on_window_should_close(cx, |window, cx| {
            super::close_window(window, cx);
            false
        });
        follow_backdrop(window, cx);
        cx.new(|cx| NoteWindow::new(target, window, cx))
    })
}

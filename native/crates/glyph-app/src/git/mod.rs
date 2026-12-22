mod prompts;
mod sync;
#[cfg(test)]
mod tests;

pub use sync::GitSync;

use gpui::App;

use crate::{commands::Command, shell::register_for_space};

pub fn init(cx: &mut App) {
    register_for_space(Command::GitSyncNow, cx, |context, window, cx| {
        context.git.update(cx, |git, cx| git.sync_now(window, cx));
    });
}

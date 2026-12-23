mod leaving;
mod suggesting;
mod switching;

use std::path::Path;

use glyph_core::api::SpaceEntry;
use gpui::{Entity, VisualTestContext};

use crate::shell::{Shell, ShellContext};

fn enter(folder: &Path, shell: &Entity<Shell>, cx: &mut VisualTestContext) -> ShellContext {
    cx.update(|window, cx| {
        shell.update(cx, |shell, cx| {
            shell.enter_space(folder, SpaceEntry::Open, window, cx);
        });
    });
    cx.run_until_parked();
    shell
        .read_with(cx, |shell, _| shell.context().cloned())
        .expect("the space opened")
}

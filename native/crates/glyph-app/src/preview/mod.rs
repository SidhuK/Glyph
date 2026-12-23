use gpui::App;

use crate::shell::ShellContext;

pub fn init(_: &mut App) {}

pub fn browse(context: &ShellContext, path: &str, cx: &mut App) {
    context.open_file(path.to_owned(), cx);
}

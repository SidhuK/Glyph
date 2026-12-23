mod filter;
mod header;
mod keys;
mod pane;
mod preview;
mod rename;
mod render;
mod row;
mod row_content;
mod row_details;
mod rows;
mod shape;
mod source;
#[cfg(test)]
mod tests;

use gpui::{App, AppContext as _};

use self::pane::FolioPane;
use crate::shell::{ShellSettings, register_list};

pub fn init(cx: &mut App) {
    register_list(
        cx,
        |_, cx| ShellSettings::get(cx).folio,
        |context, window, cx| {
            let context = context.clone();
            cx.new(|cx| FolioPane::new(context, window, cx))
        },
    );
}

mod document;
#[cfg(target_os = "macos")]
mod page;
#[cfg(target_os = "macos")]
mod web;

use gpui::{AnyView, App, SharedString, Window};

#[cfg(target_os = "macos")]
pub use page::LivePage;

#[cfg(target_os = "macos")]
pub fn live_view(source: SharedString, window: &mut Window, cx: &mut App) -> Option<AnyView> {
    match LivePage::open(source, window, cx) {
        Ok(page) => Some(page.into()),
        Err(error) => {
            tracing::error!(%error, "an embedded page cannot be shown");
            None
        }
    }
}

#[cfg(not(target_os = "macos"))]
pub fn live_view(_: SharedString, _: &mut Window, _: &mut App) -> Option<AnyView> {
    None
}

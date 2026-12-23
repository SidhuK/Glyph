use futures::StreamExt as _;
use glyph_core::Core;
use gpui::App;

use super::saves::flush_all;

pub(super) fn init(core: &Core, cx: &App) {
    let mut requests = core.save_requests();
    cx.spawn(async move |cx| {
        while let Some(reply) = requests.next().await {
            let saved = cx.update(flush_all);
            cx.background_executor()
                .spawn(async move {
                    if reply.send(saved.await).is_err() {
                        tracing::warn!("open files were saved too late for the assistant");
                    }
                })
                .detach();
        }
    })
    .detach();
}

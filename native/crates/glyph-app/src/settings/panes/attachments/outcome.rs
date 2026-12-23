use glyph_core::api::{AttachmentTrashResult, AttachmentTrashSkip};
use gpui::{App, IntoElement, SharedString, div, prelude::*, px};

use super::text;
use crate::{
    settings::parts::{error_notice, success_notice},
    t,
};

fn skipped(skip: &AttachmentTrashSkip) -> SharedString {
    let (path, reason) = match skip {
        AttachmentTrashSkip::Missing { path } => (path, text("result.missing")),
        AttachmentTrashSkip::Referenced { path } => (path, text("result.referenced")),
        AttachmentTrashSkip::Failed { path, message } => (path, message.clone().into()),
    };
    t!(
        "settings.general:attachments.result.skippedItem",
        path = path,
        reason = reason
    )
}

pub(super) fn trash_outcome(result: &AttachmentTrashResult, cx: &App) -> impl IntoElement + use<> {
    let trashed = result.trashed.len();
    let trashed = (trashed > 0).then(|| {
        let message = t!(
            "settings.general:attachments.result.trashed",
            count = trashed
        );
        success_notice(message, cx).text_left()
    });
    let kept = result.skipped.len();
    let kept = (kept > 0).then(|| {
        let title = t!("settings.general:attachments.result.skipped", count = kept);
        let items = result.skipped.iter().map(skipped);
        error_notice(title, cx).child(
            div()
                .mt(px(6.))
                .pl(px(16.))
                .children(items.map(|item| div().child(item))),
        )
    });
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .children(trashed)
        .children(kept)
}

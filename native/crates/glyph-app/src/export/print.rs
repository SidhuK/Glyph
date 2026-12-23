#[cfg(any(not(target_os = "macos"), test))]
mod elsewhere;
#[cfg(all(target_os = "macos", not(test)))]
mod webkit;

use glyph_core::api::{ExportDocument, Pictures, print_html};
use gpui::{App, AsyncWindowContext, SharedString, Window};

#[cfg(any(not(target_os = "macos"), test))]
use self::elsewhere::PrintJob;
#[cfg(all(target_os = "macos", not(test)))]
use self::webkit::PrintJob;
use super::{Source, active_note, pictures::Pages, show_failure};
use crate::{shell::ShellContext, t};

fn advice() -> SharedString {
    if cfg!(target_os = "macos") {
        t!("documentExport.tryAgain")
    } else {
        t!("documentExport.printMacOnly")
    }
}

fn fail(error: &str, window: &mut Window, cx: &mut App) {
    let title = t!("documentExport.pdfFailed");
    show_failure(title, advice(), error, window, cx);
}

async fn run(source: Source, cx: &mut AsyncWindowContext) -> Result<(), String> {
    let page = |document: &ExportDocument, pictures: &Pictures| {
        Ok((document.title.clone(), print_html(document, pictures)))
    };
    let built = cx.update(|_, cx| source.build(Pages::Print, cx, page));
    let (title, html) = built.map_err(|error| error.to_string())?.await?;
    let job = cx.update(|window, _| PrintJob::start(&title, &html, window));
    job.map_err(|error| error.to_string())??.finished().await
}

pub(super) fn print(context: &ShellContext, window: &mut Window, cx: &mut App) {
    let Some(path) = active_note(context, cx) else {
        return;
    };
    let source = match Source::of(path, context, cx) {
        Ok(source) => source,
        Err(error) => return fail(&error, window, cx),
    };
    window
        .spawn(cx, async move |cx| {
            let Err(error) = run(source, cx).await else {
                return;
            };
            if let Err(closed) = cx.update(|window, cx| fail(&error, window, cx)) {
                tracing::warn!(%closed, "the window closed before its note was printed");
            }
        })
        .detach();
}

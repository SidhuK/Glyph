use futures::channel::oneshot;
use gpui::{App, SharedString, Window};

#[derive(Clone, Debug)]
pub struct TextQuestion {
    pub title: SharedString,
    pub description: SharedString,
    pub value: SharedString,
    pub placeholder: SharedString,
    pub confirm: SharedString,
    pub cancel: SharedString,
}

pub type TextAnswer = oneshot::Receiver<Option<String>>;

#[cfg(any(not(target_os = "macos"), test))]
pub fn ask_for_text(_: &TextQuestion, _: &Window, _: &App) -> Option<TextAnswer> {
    None
}

#[cfg(all(target_os = "macos", not(test)))]
pub fn ask_for_text(question: &TextQuestion, window: &Window, cx: &App) -> Option<TextAnswer> {
    match appkit::ask(question, window, cx) {
        Ok(answer) => Some(answer),
        Err(error) => {
            tracing::error!(%error, "the system prompt did not open");
            None
        }
    }
}

#[cfg(all(target_os = "macos", not(test)))]
mod appkit {
    use std::cell::Cell;

    use block2::RcBlock;
    use objc2::{MainThreadMarker, MainThreadOnly as _};
    use objc2_app_kit::{NSAlert, NSAlertFirstButtonReturn, NSModalResponse, NSTextField};
    use objc2_foundation::{NSPoint, NSRect, NSSize, NSString};

    use super::{App, TextAnswer, TextQuestion, Window, oneshot};
    use crate::platform::appkit_window::{after_update, native};

    const ESCAPE: &str = "\u{1b}";
    const FIELD: NSRect = NSRect::new(NSPoint::new(0., 0.), NSSize::new(360., 24.));

    pub fn ask(question: &TextQuestion, window: &Window, cx: &App) -> Result<TextAnswer, String> {
        let thread = MainThreadMarker::new().ok_or("prompts need the main thread")?;
        let parent = native(window)?;
        let alert = NSAlert::new(thread);
        alert.setMessageText(&NSString::from_str(&question.title));
        alert.setInformativeText(&NSString::from_str(&question.description));
        let field = NSTextField::initWithFrame(NSTextField::alloc(thread), FIELD);
        field.setStringValue(&NSString::from_str(&question.value));
        field.setPlaceholderString(Some(&NSString::from_str(&question.placeholder)));
        alert.setAccessoryView(Some(&field));
        alert.addButtonWithTitle(&NSString::from_str(&question.confirm));
        alert
            .addButtonWithTitle(&NSString::from_str(&question.cancel))
            .setKeyEquivalent(&NSString::from_str(ESCAPE));
        alert.layout();
        alert.window().setInitialFirstResponder(Some(&field));
        let (done, answer) = oneshot::channel();
        let done = Cell::new(Some(done));
        let shown = alert.clone();
        let answered = RcBlock::new(move |response: NSModalResponse| {
            let is_confirmed = response == NSAlertFirstButtonReturn;
            let text = is_confirmed.then(|| field.stringValue().to_string());
            shown.window().orderOut(None);
            if let Some(done) = done.take()
                && done.send(text).is_err()
            {
                tracing::debug!("the window closed before its prompt was answered");
            }
        });
        after_update(
            move || {
                alert.beginSheetModalForWindow_completionHandler(&parent, Some(&answered));
            },
            cx,
        );
        Ok(answer)
    }
}

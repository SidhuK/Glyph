use std::time::Duration;

use glyph_core::rel_path::display_name_from_path;
use gpui::{AppContext as _, Context, SharedString, Window};

use super::{Kind, QuickNote, saving::Added, tuck::Tuck};
use crate::{
    editor::{StoredText, Version},
    shell::ShellContext,
    t,
    ui::Toast,
    windows::hide,
};

const CONFIRMATION: Duration = Duration::from_millis(1600);

impl QuickNote {
    pub(super) fn saved(
        &mut self,
        kind: Kind,
        sent: &str,
        added: Added,
        context: &ShellContext,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if added.index_failed {
            Toast::warning(t!("tasks.indexFailed"))
                .description(t!("tasks.indexFailedDetail"))
                .show(window, cx);
        }
        match kind {
            Kind::Note => self.clear_note(sent, window, cx),
            Kind::Task => self
                .fields
                .update(cx, |fields, cx| fields.clear(sent, window, cx)),
        }
        self.confirm(display_name_from_path(&added.path).to_owned().into(), cx);
        self.retarget(cx);
        if kind == Kind::Note {
            context.open_file(added.path, cx);
            self.tuck_away(window, cx);
        }
    }

    pub(super) fn clear_note(&mut self, sent: &str, window: &mut Window, cx: &mut Context<Self>) {
        let text = self.text(cx);
        let Some(rest) = text.strip_prefix(sent) else {
            return;
        };
        let rest = StoredText {
            text: rest.trim_start().to_owned(),
            version: Version(0),
        };
        let session = self.editor.read(cx).session().clone();
        let host = session.read(cx).host().clone();
        let kept = rest.text.clone();
        session.update(cx, |session, cx| session.replace_with(rest, cx));
        let stored = cx.background_spawn(async move { host.write(&kept, None) });
        cx.spawn(async move |_, _| {
            if let Err(error) = stored.await {
                tracing::error!(%error, "a saved quick note is still kept as a draft");
            }
        })
        .detach();
        self.focus_input(window, cx);
    }

    pub(super) fn confirm(&mut self, name: SharedString, cx: &mut Context<Self>) {
        self.confirmation = Some(name);
        self.confirming = Some(cx.spawn(async move |note, cx| {
            cx.background_executor().timer(CONFIRMATION).await;
            note.update(cx, |note, cx| {
                note.confirmation = None;
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn tuck_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let length = match cx.reduce_motion() {
            true => Duration::ZERO,
            false => Tuck::LENGTH,
        };
        self.tuck = (!length.is_zero()).then(Tuck::start);
        self.tucking = Some(cx.spawn_in(window, async move |note, cx| {
            cx.background_executor().timer(length).await;
            note.update_in(cx, |note, window, cx| {
                hide(window, cx);
                note.tuck = None;
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn stop_tucking(&mut self, cx: &mut Context<Self>) {
        if self.tucking.take().is_some() {
            self.tuck = None;
            cx.notify();
        }
    }

    pub(super) fn dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let session = self.editor.read(cx).session().clone();
        let note = session.update(cx, |session, cx| session.flush(cx));
        let task = self.store_task(cx);
        cx.spawn(async move |_, _| {
            for kept in [note, task] {
                if let Err(error) = kept.await {
                    tracing::error!(%error, "the quick note draft could not be kept");
                }
            }
        })
        .detach();
        hide(window, cx);
    }
}

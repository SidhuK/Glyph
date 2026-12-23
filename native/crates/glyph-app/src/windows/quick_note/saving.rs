use std::time::Duration;

use glyph_core::{
    api::{TaskWriteOutcome, quick_note_append, quick_note_create},
    rel_path::display_name_from_path,
    tasks::create::{TaskCreateError, TaskTarget, task_add},
};
use gpui::{AppContext as _, Context, Keystroke, SharedString, Task, Window};

use super::{Kind, Mode, QuickNote, tuck::Tuck};
use crate::{
    app::day,
    editor::{StoredText, Version},
    shell::{ShellContext, main_context},
    t,
    ui::Toast,
    windows::hide,
};

const CONFIRMATION: Duration = Duration::from_millis(1600);

struct Added {
    path: String,
    index_failed: bool,
}

impl QuickNote {
    pub(super) fn pressed(
        &mut self,
        key: &Keystroke,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        self.stop_tucking(cx);
        let held = key.modifiers;
        if !held.platform || held.alt || held.control || held.shift {
            return false;
        }
        match key.key.as_str() {
            "1" => self.choose_kind(Kind::Note, window, cx),
            "2" => self.choose_kind(Kind::Task, window, cx),
            "enter" if self.kind == Kind::Note => self.save(window, cx),
            _ => return false,
        }
        true
    }

    pub(super) fn can_save(&self, cx: &gpui::App) -> bool {
        let has_text = match self.kind {
            Kind::Note => self.characters > 0,
            Kind::Task => self.fields.read(cx).draft(cx).has_name,
        };
        has_text && !self.is_saving
    }

    fn target_space(&self, cx: &gpui::App) -> Result<ShellContext, SharedString> {
        let context = main_context(cx).ok_or_else(|| match self.kind {
            Kind::Note => t!("windows.quickNoteNeedsSpace"),
            Kind::Task => t!("quickNoteWindow.noSpace"),
        })?;
        match Self::is_missing(&context) {
            true => Err(t!("deeplink.spaceNotFound")),
            false => Ok(context),
        }
    }

    pub(super) fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_save(cx) {
            return;
        }
        let context = match self.target_space(cx) {
            Ok(context) => context,
            Err(error) => {
                self.error = Some(error);
                return cx.notify();
            }
        };
        self.is_saving = true;
        self.error = None;
        let kind = self.kind;
        let sent = match kind {
            Kind::Note => self.text(cx),
            Kind::Task => self.fields.read(cx).title_text(cx),
        };
        let work = match kind {
            Kind::Note => self.write_note(sent.clone(), cx),
            Kind::Task => self.write_task(cx),
        };
        let edits = context.saves.flush(cx);
        let saved = context.clone();
        cx.spawn_in(window, async move |note, cx| {
            let result = match edits.await {
                Ok(()) => match cx.update(|_, cx| work(&saved, cx)) {
                    Ok(work) => work.await,
                    Err(error) => Err(error.to_string()),
                },
                Err(error) => Err(error),
            };
            note.update_in(cx, |note, window, cx| {
                note.is_saving = false;
                match result {
                    Ok(added) => note.saved(kind, &sent, added, &context, window, cx),
                    Err(error) => {
                        tracing::error!(%error, "a quick note was not saved");
                        note.error = Some(error.into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn write_note(&self, text: String, cx: &gpui::App) -> Work {
        let (path, folder) = (self.path(cx), self.folder(cx));
        let (mode, today) = (self.mode, day(cx).read(cx).today());
        Box::new(move |context, cx| {
            context.run(cx, move |core, window| {
                let path = match mode {
                    Mode::New => quick_note_create(core, window, &folder, &text, today)?,
                    Mode::Append => {
                        quick_note_append(core, window, &path, &text)?;
                        path
                    }
                };
                Ok(Added {
                    path,
                    index_failed: false,
                })
            })
        })
    }

    fn write_task(&self, cx: &gpui::App) -> Work {
        let task = self.fields.read(cx).task(cx);
        let (target, today) = (TaskTarget::Note(self.path(cx)), day(cx).read(cx).today());
        Box::new(move |context, cx| {
            context.run(cx, move |core, window| {
                let added = task_add(core, window, &target, task, today);
                let added = added.map_err(|error| match error {
                    TaskCreateError::Conflict => t!("tasks.conflictChanged").to_string(),
                    error => error.to_string(),
                })?;
                let index_failed = matches!(added.outcome, TaskWriteOutcome::IndexFailed { .. });
                Ok(Added {
                    path: added.note_path,
                    index_failed,
                })
            })
        })
    }

    fn saved(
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

    fn clear_note(&mut self, sent: &str, window: &mut Window, cx: &mut Context<Self>) {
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

    fn confirm(&mut self, name: SharedString, cx: &mut Context<Self>) {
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

    fn tuck_away(&mut self, window: &mut Window, cx: &mut Context<Self>) {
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

type Work = Box<dyn FnOnce(&ShellContext, &gpui::App) -> Task<Result<Added, String>>>;

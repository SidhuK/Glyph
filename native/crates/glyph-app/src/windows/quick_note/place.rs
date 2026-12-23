use std::{path::Path, sync::Arc};

use glyph_core::{api::space_existing_files, quick_note::quick_note_path, rel_path::parent_dir};
use gpui::{App, Context, Window};

use super::{QuickNote, draft::DraftHost};
use crate::{
    app::{core, day, settings},
    shell::{ShellContext, main_context},
};

impl QuickNote {
    pub(super) fn follow_space(&mut self, cx: &mut Context<Self>) {
        let context = main_context(cx);
        let space = context.as_ref().map(|context| context.space.clone());
        if space == self.space {
            return;
        }
        self.space = space;
        self.chosen = None;
        self.exists = None;
        let tags = context.map(|context| context.tags);
        self.fields.update(cx, |fields, _| fields.use_tags(tags));
        self.retarget(cx);
    }

    pub(super) fn today_path(&self, cx: &App) -> String {
        let folder = &settings(cx).quick_notes.folder;
        quick_note_path(folder, day(cx).read(cx).today())
    }

    pub(super) fn path(&self, cx: &App) -> String {
        self.chosen.clone().unwrap_or_else(|| self.today_path(cx))
    }

    pub(super) fn folder(&self, cx: &App) -> String {
        parent_dir(&self.path(cx)).to_owned()
    }

    pub(super) fn choose(
        &mut self,
        path: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.chosen = path;
        self.confirmation = None;
        self.retarget(cx);
        self.focus_input(window, cx);
    }

    pub(super) fn retarget(&mut self, cx: &mut Context<Self>) {
        let (context, path) = (main_context(cx), self.path(cx));
        let host = DraftHost::new(core(cx).clone(), context.as_ref(), &path);
        let session = self.editor.read(cx).session().clone();
        session.update(cx, |session, cx| session.move_to(Arc::new(host), cx));
        self.check_target(context, path, cx);
        cx.notify();
    }

    pub(super) fn check_target(
        &mut self,
        context: Option<ShellContext>,
        path: String,
        cx: &mut Context<Self>,
    ) {
        let Some(context) = context else {
            return;
        };
        let wanted = path.clone();
        let found = context.run(cx, move |core, window| {
            space_existing_files(core, window, vec![wanted])
        });
        self.checking = Some(cx.spawn(async move |note, cx| {
            let found = found.await;
            note.update(cx, |note, cx| {
                match found {
                    Ok(found) => note.exists = Some((path, !found.is_empty())),
                    Err(error) => tracing::warn!(%error, "the quick note target is unknown"),
                }
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn is_missing(context: &ShellContext) -> bool {
        !Path::new(context.space.as_ref()).is_dir()
    }
}

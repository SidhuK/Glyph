use std::rc::Rc;

use glyph_core::rel_path::{basename, split_editable_file_name};
use gpui::{Context, Entity, Focusable as _, SharedString, Subscription, Window, prelude::*};

use super::pane::FolioPane;
use crate::{
    files::Renaming,
    notes::NoteItems,
    t,
    ui::{InlineRename, InlineRenameEvent},
};

pub(super) struct ActiveRename {
    pub path: SharedString,
    pub input: Entity<InlineRename>,
    _events: Subscription,
}

pub(super) struct SoughtRow {
    path: SharedString,
    missing_from: Rc<NoteItems>,
}

impl FolioPane {
    pub(super) fn sync_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let files = self.context.files.read(cx);
        let Some(renaming) = files.renaming() else {
            self.rename = None;
            self.sought = None;
            return;
        };
        let renaming = renaming.clone();
        let path = renaming.path.clone();
        if self
            .rename
            .as_ref()
            .is_some_and(|rename| rename.path == path)
        {
            return;
        }
        self.finish_rename(window, cx);
        let Some(index) = self.rows.index_of(&path) else {
            if renaming.opens && self.is_unlisted(&path, cx) {
                self.leave_unnamed(renaming, window, cx);
            }
            return;
        };
        self.sought = None;
        self.show_row(index, cx);
        let stem = split_editable_file_name(basename(&path)).0.to_owned();
        let input = cx.new(|cx| InlineRename::new(stem, t!("folio.untitled"), window, cx));
        let renamed = path.clone();
        let events = cx.subscribe_in(
            &input,
            window,
            move |pane, _, event, window, cx| match event {
                InlineRenameEvent::Cancel => {
                    let files = pane.context.files.clone();
                    files.update(cx, |files, cx| files.end_rename(&renamed, cx));
                    pane.focus_later(window, cx);
                }
                InlineRenameEvent::Commit(value) => {
                    if let Some(rename) = &pane.rename {
                        pane.commit_rename(rename, value, window, cx);
                    }
                }
            },
        );
        self.rename = Some(ActiveRename {
            path,
            input,
            _events: events,
        });
    }

    fn is_unlisted(&mut self, path: &SharedString, cx: &mut Context<Self>) -> bool {
        let items = &self.rows.items;
        let sought = self.sought.take().filter(|sought| sought.path == *path);
        let sought = sought.unwrap_or_else(|| SoughtRow {
            path: path.clone(),
            missing_from: items.clone(),
        });
        let was_read_again = !Rc::ptr_eq(&sought.missing_from, items);
        self.sought = Some(sought);
        was_read_again && self.list.read(cx).is_settled()
    }

    fn leave_unnamed(&self, renaming: Renaming, window: &mut Window, cx: &mut Context<Self>) {
        let context = self.context.clone();
        window.defer(cx, move |window, cx| {
            let path = renaming.path;
            let ended = context
                .files
                .update(cx, |files, cx| files.end_rename(&path, cx));
            if ended.is_some_and(|ended| ended.is_new) {
                context.write_in(path, window, cx);
            }
        });
    }

    fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        if let Some(value) = rename.input.read(cx).unsent(cx) {
            cx.defer_in(window, move |pane, window, cx| {
                pane.commit_rename(&rename, &value, window, cx);
            });
        }
    }

    fn commit_rename(
        &self,
        rename: &ActiveRename,
        value: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (stem, extension) = split_editable_file_name(basename(&rename.path));
        let stem = match value.trim() {
            "" => stem,
            value => value,
        };
        let new_name = format!("{stem}{extension}");
        let (path, input) = (rename.path.clone(), rename.input.clone());
        let focus = self.focus.clone();
        let old_path = path.clone();
        self.context.rename_path(
            &path,
            &new_name,
            window,
            cx,
            move |context, renamed, window, cx| match renamed {
                Some(renamed) => {
                    let ended = context
                        .files
                        .update(cx, |files, cx| files.end_rename(&old_path, cx));
                    if !input.focus_handle(cx).is_focused(window) {
                        return;
                    }
                    if ended.is_some_and(|renaming| renaming.is_new) {
                        context.write_in(renamed.into(), window, cx);
                    } else {
                        focus.focus(window, cx);
                    }
                }
                None => input.update(cx, |input, cx| input.reopen(cx)),
            },
        );
    }
}

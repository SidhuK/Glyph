use glyph_core::rel_path::{basename, split_editable_file_name};
use gpui::{Context, Entity, Focusable as _, SharedString, Subscription, Window, prelude::*};

use super::pane::FolioPane;
use crate::{
    t,
    ui::{InlineRename, InlineRenameEvent},
};

pub(super) struct ActiveRename {
    pub path: SharedString,
    pub input: Entity<InlineRename>,
    _events: Subscription,
}

impl FolioPane {
    pub(super) fn sync_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let files = self.context.files.read(cx);
        let Some(renaming) = files.renaming() else {
            self.rename = None;
            return;
        };
        let (path, is_file) = (renaming.path.clone(), renaming.opens);
        if self
            .rename
            .as_ref()
            .is_some_and(|rename| rename.path == path)
        {
            return;
        }
        let Some(index) = self.rows.index_of(&path) else {
            self.rename = None;
            if is_file && !self.source.names_new_notes() && self.list.read(cx).is_settled() {
                self.leave_unnamed(path, cx);
            }
            return;
        };
        self.show_row(index, cx);
        let stem = split_editable_file_name(basename(&path)).0.to_owned();
        let input = cx.new(|cx| InlineRename::new(stem, t!("folio.untitled"), window, cx));
        let events = cx.subscribe_in(&input, window, |pane, _, event, window, cx| match event {
            InlineRenameEvent::Cancel => {
                let files = pane.context.files.clone();
                files.update(cx, |files, cx| files.end_rename(cx));
                pane.focus_later(window, cx);
            }
            InlineRenameEvent::Commit(value) => pane.commit_rename(value, window, cx),
        });
        self.rename = Some(ActiveRename {
            path,
            input,
            _events: events,
        });
    }

    fn leave_unnamed(&self, path: SharedString, cx: &mut Context<Self>) {
        let files = self.context.files.clone();
        cx.defer(move |cx| {
            files.update(cx, |files, cx| {
                if files
                    .renaming()
                    .is_some_and(|renaming| renaming.path == path)
                {
                    files.end_rename(cx);
                }
            });
        });
    }

    fn commit_rename(&mut self, value: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = &self.rename else {
            return;
        };
        let (stem, extension) = split_editable_file_name(basename(&rename.path));
        let stem = match value.trim() {
            "" => stem,
            value => value,
        };
        let new_name = format!("{stem}{extension}");
        let (path, input) = (rename.path.clone(), rename.input.clone());
        let focus = self.focus.clone();
        self.context.rename_path(
            &path,
            &new_name,
            window,
            cx,
            move |context, renamed, window, cx| match renamed {
                Some(renamed) => {
                    let ended = context.files.update(cx, |files, cx| files.end_rename(cx));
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

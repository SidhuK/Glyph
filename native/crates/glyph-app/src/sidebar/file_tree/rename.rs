use glyph_core::rel_path::{basename, split_editable_file_name};
use gpui::{Context, Entity, Focusable as _, SharedString, Subscription, Window, prelude::*};

use super::FileTree;
use crate::{
    t,
    ui::{InlineRename, InlineRenameEvent},
};

pub(super) struct ActiveRename {
    pub path: SharedString,
    is_dir: bool,
    pub input: Entity<InlineRename>,
    _events: Subscription,
}

impl FileTree {
    pub(super) fn sync_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let files = self.context.files.read(cx);
        let Some(renaming) = files.renaming().cloned() else {
            self.rename = None;
            return;
        };
        if self
            .rename
            .as_ref()
            .is_some_and(|rename| rename.path == renaming.path)
        {
            return;
        }
        self.finish_rename(window, cx);
        let Some(row) = self.rows.iter().find(|row| *row.path() == *renaming.path) else {
            return;
        };
        let is_dir = row.is_dir();
        let name = basename(&renaming.path).to_owned();
        let (value, placeholder) = if is_dir {
            (name, t!("collections.creator.newFolder"))
        } else {
            (
                split_editable_file_name(&name).0.to_owned(),
                t!("tabs.untitled"),
            )
        };
        let input = cx.new(|cx| InlineRename::new(value, placeholder, window, cx));
        let path = renaming.path.clone();
        let events = cx.subscribe_in(
            &input,
            window,
            move |tree, _, event, window, cx| match event {
                InlineRenameEvent::Cancel => {
                    let files = tree.context.files.clone();
                    files.update(cx, |files, cx| files.end_rename(&path, cx));
                }
                InlineRenameEvent::Commit(value) => {
                    if let Some(rename) = &tree.rename {
                        tree.commit_rename(rename, value, window, cx);
                    }
                }
            },
        );
        self.rename = Some(ActiveRename {
            path: renaming.path,
            is_dir,
            input,
            _events: events,
        });
    }

    fn finish_rename(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(rename) = self.rename.take() else {
            return;
        };
        if let Some(value) = rename.input.read(cx).unsent(cx) {
            cx.defer_in(window, move |tree, window, cx| {
                tree.commit_rename(&rename, &value, window, cx);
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
        let is_dir = rename.is_dir;
        let name = basename(&rename.path);
        let value = value.trim();
        let new_name = if is_dir {
            value.to_owned()
        } else {
            let (stem, extension) = split_editable_file_name(name);
            let stem = if value.is_empty() { stem } else { value };
            format!("{stem}{extension}")
        };
        let new_name = if new_name.is_empty() {
            name.to_owned()
        } else {
            new_name
        };
        let input = rename.input.clone();
        let path = rename.path.clone();
        let old_path = path.clone();
        self.context.rename_path(
            &path,
            &new_name,
            window,
            cx,
            move |context, renamed, window, cx| {
                let Some(renamed) = renamed else {
                    return input.update(cx, |input, cx| input.reopen(cx));
                };
                let ended = context
                    .files
                    .update(cx, |files, cx| files.end_rename(&old_path, cx));
                let Some(ended) = ended.filter(|ended| ended.opens && !is_dir) else {
                    return;
                };
                let writes = ended.is_new && input.focus_handle(cx).is_focused(window);
                context.open_file(renamed.clone(), cx);
                if writes {
                    context.write_in(renamed.into(), window, cx);
                }
            },
        );
    }
}

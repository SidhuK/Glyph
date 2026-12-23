use std::path::Path;

use glyph_core::{
    api::{
        FileTreeMove, LinkRewriteResult, canvas_create, file_tree_delete, file_tree_move,
        file_tree_rename, folder_create, note_create, pinned_files_toggle, space_duplicate_path,
        space_relativize_path,
    },
    file_tree::names::folder_location_label,
    rel_path::{basename, is_markdown_path, normalize_rel_path, parent_dir},
    space_changes::PathChange,
};
use gpui::{App, Focusable as _, PromptButton, PromptLevel, SharedString, Window};

use super::folder_tree::ancestors;
use crate::{
    editor::note_at,
    shell::{ShellContext, show_space_error},
    t,
    ui::{Toast, report_error},
};

const NEW_FOLDER: &str = "New Folder";

pub(super) fn show_link_result(links: &LinkRewriteResult, window: &mut Window, cx: &mut App) {
    if !links.skipped_files.is_empty() {
        let paths = links.skipped_files.join("\n");
        return Toast::warning(t!("linkRewrite.incomplete"))
            .description(t!("linkRewrite.skipped", paths = paths))
            .show(window, cx);
    }
    if !links.changed_files.is_empty() {
        let files = links.changed_files.len();
        Toast::success(t!("linkRewrite.updatedLinks", count = links.changed_links))
            .description(t!("linkRewrite.repairedFiles", count = files))
            .show(window, cx);
    }
}

impl ShellContext {
    pub fn new_note_dir(&self, cx: &App) -> String {
        if let Some(folder) = self.home_folder(cx) {
            return folder;
        }
        let settings = self.settings(cx);
        match &settings.note_creation.default_folder {
            Some(folder) => folder.clone(),
            None => self.selected_dir(cx),
        }
    }

    pub fn selected_dir(&self, cx: &App) -> String {
        if let Some(dir) = self.files.read(cx).active_dir() {
            return dir.to_string();
        }
        self.open_path(cx)
            .map(|path| parent_dir(&path).to_owned())
            .unwrap_or_default()
    }

    pub fn create_note(
        &self,
        dir: &str,
        title: Option<&str>,
        opens: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        let (dir, title) = (dir.to_owned(), title.map(str::to_owned));
        let names_itself = title.is_none();
        self.act(
            window,
            cx,
            move |core, window| note_create(core, window, &dir, title.as_deref()),
            move |context, path, _, cx| context.show_created(&path, opens, names_itself, cx),
        );
    }

    pub fn create_canvas(&self, dir: &str, window: &mut Window, cx: &mut App) {
        let dir = dir.to_owned();
        self.act(
            window,
            cx,
            move |core, window| canvas_create(core, window, &dir),
            |context, path, _, cx| context.show_created(&path, true, true, cx),
        );
    }

    pub(super) fn show_created(&self, path: &str, opens: bool, names: bool, cx: &mut App) {
        self.files.update(cx, |files, cx| {
            files.reload_parent(path, cx);
            if names {
                files.name_new(path, cx);
            } else {
                files.show(path, cx);
            }
        });
        if opens {
            self.open_file(path.to_owned(), cx);
        }
    }

    pub fn write_in(&self, path: SharedString, window: &mut Window, cx: &mut App) {
        let context = self.clone();
        window.defer(cx, move |window, cx| {
            if let Some(note) = note_at(&context, &path, cx) {
                note.focus_handle(cx).focus(window, cx);
            }
        });
    }

    pub fn create_folder(&self, dir: &str, window: &mut Window, cx: &mut App) {
        self.create_folder_then(dir, window, cx, |_, _, _, _| {});
    }

    pub fn create_folder_then(
        &self,
        dir: &str,
        window: &mut Window,
        cx: &mut App,
        then: impl FnOnce(&Self, String, &mut Window, &mut App) + 'static,
    ) {
        let chosen = cx.prompt_for_new_path(&self.absolute(dir), Some(NEW_FOLDER));
        let dir = normalize_rel_path(dir);
        self.finish_prompt(chosen, window, cx, move |context, path, window, cx| {
            let label = folder_location_label(Some(&context.space), &dir);
            let within = dir.clone();
            let task = context.run(cx, move |core, window| {
                let chosen = path.to_string_lossy().into_owned();
                let path = normalize_rel_path(&space_relativize_path(core, window, chosen)?);
                if parent_dir(&path) != within {
                    return Err(t!("fileTree.chooseInsideFolder", folder = label).to_string());
                }
                folder_create(core, window, &within, basename(&path))
            });
            context.finish(
                task,
                window,
                cx,
                |context, created, window, cx| match created {
                    Ok(path) => {
                        context.files.update(cx, |files, cx| {
                            files.reload_parent(&path, cx);
                            files.show(&path, cx);
                            files.select_dir(Some(path.clone().into()), cx);
                        });
                        then(context, path, window, cx);
                    }
                    Err(error) => {
                        report_error(t!("fileTree.createFolderFailed"), &error, window, cx)
                    }
                },
            );
        });
    }

    pub fn rename_path(
        &self,
        path: &str,
        new_name: &str,
        window: &mut Window,
        cx: &mut App,
        done: impl FnOnce(&Self, Option<String>, &mut Window, &mut App) + 'static,
    ) {
        let (from, name) = (path.to_owned(), new_name.to_owned());
        self.relocate(
            path,
            window,
            cx,
            move |core, window| file_tree_rename(core, window, &from, &name),
            done,
        );
    }

    pub fn move_path(
        &self,
        path: &str,
        target_dir: &str,
        window: &mut Window,
        cx: &mut App,
        done: impl FnOnce(&Self, String, &mut Window, &mut App) + 'static,
    ) {
        if parent_dir(path) == target_dir {
            return;
        }
        let (from, target) = (path.to_owned(), target_dir.to_owned());
        self.relocate(
            path,
            window,
            cx,
            move |core, window| file_tree_move(core, window, &from, &target),
            |context, moved, window, cx| {
                if let Some(moved) = moved {
                    done(context, moved, window, cx);
                }
            },
        );
    }

    fn relocate(
        &self,
        path: &str,
        window: &mut Window,
        cx: &mut App,
        work: impl FnOnce(&glyph_core::Core, &str) -> Result<FileTreeMove, String> + Send + 'static,
        done: impl FnOnce(&Self, Option<String>, &mut Window, &mut App) + 'static,
    ) {
        let from = path.to_owned();
        let saved = self.saves.flush(cx);
        self.finish(saved, window, cx, |context, saved, window, cx| {
            if let Err(error) = saved {
                show_space_error(error, window, cx);
                return done(context, None, window, cx);
            }
            let moved = context.run(cx, work);
            context.finish(
                moved,
                window,
                cx,
                move |context, moved, window, cx| match moved {
                    Ok(moved) => {
                        context.show_moved(&from, &moved, window, cx);
                        done(context, Some(moved.path), window, cx);
                    }
                    Err(error) => {
                        show_space_error(error, window, cx);
                        done(context, None, window, cx);
                    }
                },
            );
        });
    }

    pub(super) fn show_moved(
        &self,
        from: &str,
        moved: &FileTreeMove,
        window: &mut Window,
        cx: &mut App,
    ) {
        if from == moved.path {
            return;
        }
        show_link_result(&moved.links, window, cx);
        if let Some(error) = &moved.appearance_error {
            tracing::error!(%error, "the icon and colour did not follow a moved file");
        }
        self.follow_change(
            PathChange::Rename {
                from: from.to_owned(),
                to: moved.path.clone(),
                recursive: true,
            },
            cx,
        );
        self.files
            .update(cx, |files, cx| files.reload_parent(&moved.path, cx));
    }

    fn follow_change(&self, change: PathChange, cx: &mut App) {
        self.files.update(cx, |files, cx| {
            files.follow_path(&change);
            cx.notify();
        });
        self.navigation
            .update(cx, |navigation, cx| navigation.follow(&change, cx));
    }

    pub fn delete_path(&self, path: &str, is_folder: bool, window: &mut Window, cx: &mut App) {
        let question = match is_folder {
            true => t!("fileTree.confirmDeleteFolder"),
            false => t!("folio.delete.confirmFile"),
        };
        self.confirm_delete(path, is_folder, &question, window, cx);
    }

    pub fn delete_listed(&self, path: &str, window: &mut Window, cx: &mut App) {
        let question = match is_markdown_path(path) {
            true => t!("folio.delete.confirmNote"),
            false => t!("folio.delete.confirmFile"),
        };
        self.confirm_delete(path, false, &question, window, cx);
    }

    fn confirm_delete(
        &self,
        path: &str,
        is_folder: bool,
        question: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        let answer = window.prompt(
            PromptLevel::Warning,
            &t!("folio.delete.title"),
            Some(question),
            &[
                PromptButton::ok(t!("folio.delete.confirm")),
                PromptButton::cancel(t!("folio.delete.cancel")),
            ],
            cx,
        );
        let path = path.to_owned();
        let task = cx.spawn(async move |_| answer.await);
        self.finish(task, window, cx, move |context, answer, window, cx| {
            if answer == Ok(0) {
                context.delete_now(path, is_folder, window, cx);
            }
        });
    }

    pub fn delete_now(&self, path: String, is_folder: bool, window: &mut Window, cx: &mut App) {
        let deleted = path.clone();
        let saved = self.saves.flush(cx);
        self.finish(saved, window, cx, move |context, saved, window, cx| {
            if let Err(error) = saved {
                tracing::warn!(%error, "deleting without the last edits, which stay in a copy");
            }
            context.act(
                window,
                cx,
                move |core, window| file_tree_delete(core, window, &deleted, is_folder),
                move |context, appearance_error, _, cx| {
                    if let Some(error) = appearance_error {
                        tracing::error!(%error, "the icon and colour of a deleted file stayed");
                    }
                    let recursive = is_folder;
                    context.follow_change(PathChange::Remove { path, recursive }, cx);
                },
            );
        });
    }

    pub fn duplicate_file(&self, path: &str, window: &mut Window, cx: &mut App) {
        let path = path.to_owned();
        self.act_after_saving(
            window,
            cx,
            move |core, window| space_duplicate_path(core, window, path),
            |context, copy, _, cx| {
                let path = normalize_rel_path(&copy.rel_path);
                context.files.update(cx, |files, cx| {
                    files.insert(copy, cx);
                    files.start_rename(&path, true, cx);
                });
            },
        );
    }

    pub fn toggle_pin(&self, path: &str, window: &mut Window, cx: &mut App) {
        let path = path.to_owned();
        self.act(
            window,
            cx,
            move |core, window| pinned_files_toggle(core, window, path),
            |context, pinned, _, cx| {
                context
                    .files
                    .update(cx, |files, cx| files.set_pinned(pinned, cx));
            },
        );
    }

    pub fn reveal_in_finder(&self, path: &str, cx: &App) {
        cx.reveal_path(Path::new(&self.absolute(path)));
    }

    pub fn show_in_tree(&self, dir: &str, cx: &mut App) {
        self.layout
            .update(cx, |layout, cx| layout.set_sidebar_collapsed(false, cx));
        self.files.update(cx, |files, cx| {
            files.select_dir(Some(dir.to_owned().into()), cx);
            let mut dirs = ancestors(dir);
            dirs.push(dir.to_owned());
            files.open_dirs(dirs, cx);
            files.show(dir, cx);
        });
        let dir = dir.to_owned().into();
        self.sidebar
            .update(cx, |sidebar, cx| sidebar.reveal(dir, cx));
    }

    pub fn rename_in_tree(&self, path: &str, cx: &mut App) {
        self.layout
            .update(cx, |layout, cx| layout.set_sidebar_collapsed(false, cx));
        self.sidebar.update(cx, |sidebar, cx| {
            sidebar.show(crate::sidebar::SidebarView::Files, cx)
        });
        self.files
            .update(cx, |files, cx| files.start_rename(path, true, cx));
    }
}

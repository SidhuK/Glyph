use glyph_core::{
    api::space_setting_write,
    deeplink::build::build_note_deeplink,
    note_properties::workflow::STATUS,
    rel_path::{is_markdown_path, parent_dir},
    settings::{
        SettingsScope, parse::MAX_SIDEBAR_FOLDER_TABS, space_settings::SIDEBAR_FOLDER_TABS,
    },
};
use gpui::{App, ClipboardItem, SharedString, Window};

use crate::{
    i18n::translate,
    shell::{ShellContext, note_window_opener},
    t,
    ui::{Menu, MenuItem, Toast, report_error},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FileMenuPlace {
    Tree,
    List { status: Option<String> },
}

fn copy(text: String, message: impl Into<SharedString>, window: &mut Window, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text));
    Toast::success(message).show(window, cx);
}

impl ShellContext {
    fn item(
        &self,
        label: SharedString,
        path: &str,
        act: impl Fn(&Self, &str, &mut Window, &mut App) + 'static,
    ) -> MenuItem {
        let (context, path) = (self.clone(), path.to_owned());
        MenuItem::new(label, move |window, cx| act(&context, &path, window, cx))
    }

    pub fn copy_relative_path(&self, path: &str, window: &mut Window, cx: &mut App) {
        let text = if path.is_empty() { "/" } else { path };
        copy(
            text.to_owned(),
            t!("fileTree.copiedRelativePath"),
            window,
            cx,
        );
    }

    pub fn copy_absolute_path(&self, path: &str, window: &mut Window, cx: &mut App) {
        let text = self.absolute(path).to_string_lossy().into_owned();
        copy(text, t!("fileTree.copiedAbsolutePath"), window, cx);
    }

    pub fn copy_deeplink(&self, path: &str, window: &mut Window, cx: &mut App) {
        match build_note_deeplink(&self.space, path) {
            Ok(link) => copy(link, t!("fileTree.deeplinkCopied"), window, cx),
            Err(error) => {
                let title = t!("fileTree.deeplinkCopyFailed");
                report_error(title, &format!("{error:?}"), window, cx);
            }
        }
    }

    fn status_menu(&self, path: &str, status: Option<&str>) -> MenuItem {
        let current = status.and_then(|status| STATUS.key(status));
        let items = STATUS.choices(status).into_iter().map(|choice| {
            let label = if choice.custom {
                choice.label.clone().into()
            } else {
                translate(
                    &format!("shell:collections.status.{}", choice.id),
                    None,
                    &[],
                )
            };
            let value = choice.label;
            self.item(label, path, move |context, path, window, cx| {
                context.set_note_status(path, &value, window, cx);
            })
            .checked(current.as_deref() == Some(choice.id.as_str()))
        });
        MenuItem::submenu(t!("fileTree.status"), Menu::new().items(items))
    }

    pub fn file_menu(&self, path: &str, place: &FileMenuPlace, cx: &App) -> Menu {
        let is_note = is_markdown_path(path);
        let (in_list, status) = match place {
            FileMenuPlace::Tree => (false, None),
            FileMenuPlace::List { status } => (true, status.as_deref()),
        };
        let is_pinned = self.files.read(cx).is_pinned(path);
        let dir = parent_dir(path);
        let mut menu =
            Menu::new().item(
                self.item(t!("fileTree.open"), path, |context, path, _, cx| {
                    context.open_file(path.to_owned(), cx);
                }),
            );
        if is_note && in_list {
            menu =
                menu.item(
                    self.item(t!("fileTree.openInNewTab"), path, |context, path, _, cx| {
                        context.open_in_new_tab(path.to_owned(), cx);
                    }),
                );
        }
        if is_note && let Some(opener) = note_window_opener(cx) {
            let label = t!("fileTree.openInNewWindow");
            menu = menu.item(self.item(label, path, move |context, path, window, cx| {
                opener(context, path, window, cx);
            }));
        }
        if in_list {
            menu = menu.item(
                self.item(t!("fileTree.showInFolder"), dir, |context, dir, _, cx| {
                    context.browse_folder(dir, cx);
                }),
            );
        }
        menu = menu
            .item(
                self.item(t!("fileTree.showInFinder"), path, |context, path, _, cx| {
                    context.reveal_in_finder(path, cx);
                }),
            )
            .items(copy_path_items(self, path));
        if is_note {
            menu = menu.item(self.item(t!("fileTree.copyDeeplink"), path, Self::copy_deeplink));
        }
        menu = menu
            .separator()
            .item(
                self.item(t!("fileTree.rename"), path, |context, path, _, cx| {
                    let files = context.files.clone();
                    files.update(cx, |files, cx| files.start_rename(path, true, cx));
                }),
            )
            .item(self.item(t!("fileTree.duplicateFile"), path, Self::duplicate_file))
            .item(self.item(
                if is_pinned {
                    t!("fileTree.unpinFile")
                } else {
                    t!("fileTree.pinFile")
                },
                path,
                Self::toggle_pin,
            ))
            .item(self.appearance_item(path));
        if is_note {
            menu = menu.item(self.status_menu(path, status));
        }
        menu = menu.separator().items(self.create_items(dir)).separator();
        if is_note && self.settings(cx).archive.enabled {
            let archived = self.files.read(cx).is_archived(path);
            let label = if archived {
                t!("noteCollections.unarchive")
            } else {
                t!("noteCollections.archive")
            };
            menu = menu.item(self.item(label, path, move |context, path, window, cx| {
                context.set_archived(vec![path.to_owned()], !archived, window, cx);
            }));
        }
        menu.item(self.item(
            t!("fileTree.deleteFile"),
            path,
            move |context, path, window, cx| match in_list {
                true => context.delete_listed(path, window, cx),
                false => context.delete_path(path, false, window, cx),
            },
        ))
    }

    fn create_items(&self, dir: &str) -> [MenuItem; 3] {
        [
            self.item(t!("fileTree.addFile"), dir, |context, dir, window, cx| {
                context.create_note(dir, None, false, window, cx);
            }),
            self.item(
                t!("fileTree.createFromTemplate"),
                dir,
                Self::create_from_template,
            ),
            self.item(t!("fileTree.addFolder"), dir, Self::create_folder),
        ]
    }

    pub fn import_items(&self, dir: &str) -> [MenuItem; 2] {
        [
            self.item(t!("fileTree.importFilesHere"), dir, Self::import_files),
            self.item(t!("fileTree.importFolderHere"), dir, Self::import_folder),
        ]
    }

    fn appearance_item(&self, path: &str) -> MenuItem {
        self.item(t!("fileTree.iconAndColor"), path, Self::pick_appearance)
    }

    pub fn folder_menu(&self, dir: &str, cx: &App) -> Menu {
        let tabs = &self.settings(cx).ui.sidebar_folder_tabs;
        let is_tab = tabs.iter().any(|tab| tab == dir);
        let tab_label = if is_tab {
            t!("fileTree.removeFolderTab")
        } else {
            t!("fileTree.addFolderTab")
        };
        Menu::new()
            .items(self.create_items(dir))
            .items(self.import_items(dir))
            .separator()
            .item(
                self.item(t!("fileTree.showInFinder"), dir, |context, dir, _, cx| {
                    context.reveal_in_finder(dir, cx);
                }),
            )
            .items(copy_path_items(self, dir))
            .separator()
            .item(
                self.item(tab_label, dir, Self::toggle_folder_tab)
                    .disabled(!is_tab && tabs.len() >= MAX_SIDEBAR_FOLDER_TABS),
            )
            .item(
                self.item(t!("fileTree.rename"), dir, |context, dir, _, cx| {
                    let files = context.files.clone();
                    files.update(cx, |files, cx| files.start_rename(dir, false, cx));
                }),
            )
            .item(self.appearance_item(dir))
            .separator()
            .item(self.item(
                t!("fileTree.deleteFolder"),
                dir,
                |context, dir, window, cx| {
                    context.delete_path(dir, true, window, cx);
                },
            ))
    }

    pub fn toggle_folder_tab(&self, dir: &str, window: &mut Window, cx: &mut App) {
        let mut tabs = self.settings(cx).ui.sidebar_folder_tabs.clone();
        match tabs.iter().position(|tab| tab == dir) {
            Some(index) => {
                tabs.remove(index);
            }
            None => tabs.push(dir.to_owned()),
        }
        let scope = SettingsScope::space(&self.space);
        let written = self.run(cx, move |core, _| {
            space_setting_write(core, &SIDEBAR_FOLDER_TABS, &tabs, &scope)
        });
        self.finish(written, window, cx, |_, written, window, cx| {
            if let Err(error) = written {
                report_error(t!("sidebar.folderTabUpdateFailed"), &error, window, cx);
            }
        });
    }
}

pub fn copy_path_items(context: &ShellContext, path: &str) -> [MenuItem; 2] {
    [
        context.item(
            t!("fileTree.copyRelativePath"),
            path,
            ShellContext::copy_relative_path,
        ),
        context.item(
            t!("fileTree.copyAbsolutePath"),
            path,
            ShellContext::copy_absolute_path,
        ),
    ]
}

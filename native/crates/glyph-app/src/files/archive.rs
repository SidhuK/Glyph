use glyph_core::api::{
    DatabaseCellValue, DatabaseColumn, NoteBatchResult, databases_update_cell, notes_set_archived,
};
use gpui::{App, Window};

use crate::{
    shell::ShellContext,
    t,
    ui::{Toast, report_error},
};

fn status_column() -> DatabaseColumn {
    DatabaseColumn {
        id: "property:status".into(),
        column_type: "property".into(),
        label: "Status".into(),
        icon: None,
        width: None,
        visible: true,
        property_key: Some("status".into()),
        property_kind: Some("status".into()),
    }
}

impl ShellContext {
    pub fn set_archived(
        &self,
        paths: Vec<String>,
        archived: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        if paths.is_empty() {
            return;
        }
        if !self.settings(cx).archive.enabled {
            let reason = t!("noteCollections.enableArchive");
            return report_error(t!("noteCollections.actionFailed"), &reason, window, cx);
        }
        let saved = self.saves.flush(cx);
        self.finish(saved, window, cx, move |context, saved, window, cx| {
            if let Err(error) = saved {
                tracing::error!(%error, "notes could not be saved before archiving");
                let reason = t!("noteCollections.unsaved");
                return report_error(t!("noteCollections.actionFailed"), &reason, window, cx);
            }
            let space = context.space.to_string();
            let work = context.run(cx, move |core, window| {
                notes_set_archived(core, window, paths, archived, space)
            });
            context.finish(
                work,
                window,
                cx,
                move |context, result, window, cx| match result {
                    Ok(result) => context.show_archived(result, archived, window, cx),
                    Err(error) => {
                        report_error(t!("noteCollections.actionFailed"), &error, window, cx);
                    }
                },
            );
        });
    }

    fn show_archived(
        &self,
        result: NoteBatchResult,
        archived: bool,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.files.update(cx, |files, cx| files.load_archived(cx));
        if !result.failures.is_empty() {
            let failures: Vec<String> = result
                .failures
                .iter()
                .map(|failure| format!("{}: {}", failure.path, failure.error))
                .collect();
            Toast::error(t!("noteCollections.partialFailure"))
                .description(failures.join("\n"))
                .show(window, cx);
        }
        let changed = result.changed_paths;
        if changed.is_empty() {
            return;
        }
        let title = if archived {
            t!("noteCollections.archivedCount", count = changed.len())
        } else {
            t!("noteCollections.restoredCount", count = changed.len())
        };
        let context = self.clone();
        Toast::success(title)
            .action(t!("noteCollections.undo"), move |window, cx| {
                context.set_archived(changed.clone(), !archived, window, cx);
            })
            .show(window, cx);
    }

    pub fn set_note_status(&self, path: &str, status: &str, window: &mut Window, cx: &mut App) {
        let (path, status) = (path.to_owned(), status.to_owned());
        let saved = self.saves.flush(cx);
        self.finish(saved, window, cx, move |context, saved, window, cx| {
            if let Err(error) = saved {
                return report_error(t!("fileTree.statusUpdateFailed"), &error, window, cx);
            }
            let value = DatabaseCellValue {
                kind: "status".into(),
                value_text: Some(status),
                value_bool: None,
                value_list: Vec::new(),
            };
            let work = context.run(cx, move |core, window| {
                databases_update_cell(core, window, path, status_column(), value, Some(true))
            });
            context.finish(work, window, cx, |_, result, window, cx| {
                if let Err(error) = result {
                    report_error(t!("fileTree.statusUpdateFailed"), &error, window, cx);
                }
            });
        });
    }
}

use std::collections::HashMap;

use glyph_core::api::{DirChildSummary, space_dir_children_summary, task_summaries_for_paths};
use gpui::Context;

use super::Files;
use crate::app;

#[derive(Default)]
pub(super) struct Details {
    pub counts: HashMap<String, u32>,
    pub tasks: HashMap<String, (u32, u32)>,
}

impl Files {
    fn note_paths(&self) -> Vec<String> {
        let entries = self
            .tree
            .loaded()
            .filter_map(|dir| self.tree.entries(dir))
            .flatten();
        entries
            .filter(|entry| entry.is_markdown)
            .map(|entry| entry.rel_path.clone())
            .collect()
    }

    pub(super) fn load_details(&mut self, cx: &mut Context<Self>) {
        let ui = &app::settings(cx).ui;
        let all_files = ui.show_non_markdown_files;
        let notes = if ui.show_task_progress_rings && !ui.folio_mode {
            self.note_paths()
        } else {
            Vec::new()
        };
        let parents: Vec<String> = self.tree.loaded().cloned().collect();
        let loaded = self.access.run(cx, move |core, window| {
            let counts = space_dir_children_summary(core, window, parents)?;
            let tasks = if notes.is_empty() {
                Vec::new()
            } else {
                task_summaries_for_paths(core, window, notes)?
            };
            Ok::<_, String>((counts, tasks))
        });
        self._details = Some(cx.spawn(async move |files, cx| {
            let loaded = loaded.await;
            let shown = files.update(cx, |files, cx| match loaded {
                Ok((counts, tasks)) => {
                    files.details = Details {
                        counts: folder_counts(counts, all_files),
                        tasks: tasks
                            .into_iter()
                            .filter(|task| task.total_count > 0)
                            .map(|task| (task.note_path, (task.completed_count, task.total_count)))
                            .collect(),
                    };
                    cx.notify();
                }
                Err(error) => tracing::warn!(%error, "folder counts could not be read"),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the space closed before its folder counts were read");
            }
        }));
    }
}

fn folder_counts(summaries: Vec<DirChildSummary>, all_files: bool) -> HashMap<String, u32> {
    let counts = summaries.into_iter().map(|summary| {
        let count = if all_files {
            summary.total_files_recursive
        } else {
            summary.total_documents_recursive
        };
        (summary.dir_rel_path, count)
    });
    counts.collect()
}

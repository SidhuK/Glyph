use std::rc::Rc;

use glyph_core::{
    api::{
        DatabaseCellValue, DatabaseColumn, DatabaseCreateRowInitialValue, NewDatabaseView,
        databases_create, databases_create_row, databases_status_color_set, databases_update_cell,
    },
    rel_path::{basename, split_editable_file_name},
};
use gpui::{Context, SharedString, Task, Window};

use super::Collections;

const STOPPED: &str = "the collection could not be saved";

fn renamed_file(path: &str, title: &str) -> String {
    let (_, extension) = split_editable_file_name(basename(path));
    format!("{title}{extension}")
}

impl Collections {
    pub fn save_cell(
        &mut self,
        path: &str,
        column: DatabaseColumn,
        value: DatabaseCellValue,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), SharedString>> {
        let path = path.to_owned();
        let flushed = self.context.saves.flush(cx);
        let (writer, note) = (self.writer.clone(), path.clone());
        let epoch = self.epoch;
        cx.spawn(async move |collections, cx| {
            let saved = match flushed.await {
                Ok(()) => writer
                    .run(move |core, window| {
                        databases_update_cell(core, window, note, column, value, None)
                    })
                    .await
                    .unwrap_or_else(|_| Err(STOPPED.to_owned())),
                Err(error) => Err(error),
            };
            let result = saved.as_ref().map(|_| ()).map_err(SharedString::from);
            let shown = collections.update(cx, |collections, cx| {
                match saved {
                    Ok(row) if collections.epoch == epoch => {
                        collections.error = None;
                        collections.rows.put(&path, row);
                    }
                    Ok(_) => {}
                    Err(error) => collections.error = Some(error.into()),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the collection closed before the cell was saved");
            }
            result
        })
    }

    pub fn rename_row(
        &mut self,
        path: &str,
        title: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let title = title.trim();
        if title.is_empty() {
            return;
        }
        let (from, collections) = (path.to_owned(), cx.entity().downgrade());
        let name = renamed_file(path, title);
        self.context
            .clone()
            .rename_path(path, &name, window, cx, move |_, renamed, _, cx| {
                let Some(renamed) = renamed else {
                    return;
                };
                let followed = collections.update(cx, |collections, cx| {
                    collections.follow_renamed_row(&from, &renamed, cx);
                });
                if let Err(error) = followed {
                    tracing::debug!(%error, "the collection closed before the note was renamed");
                }
            });
    }

    fn follow_renamed_row(&mut self, from: &str, to: &str, cx: &mut Context<Self>) {
        if let Some(row) = self.rows.find(from) {
            let mut row = row.as_ref().clone();
            row.note_path = to.to_owned();
            row.title = split_editable_file_name(basename(to)).0.to_owned();
            self.rows.put(from, row);
        }
        if self.selected_row.as_ref().is_some_and(|path| path == from) {
            self.selected_row = Some(to.to_owned().into());
        }
        cx.notify();
    }

    pub fn create_row(
        &mut self,
        lane: Option<(DatabaseColumn, String)>,
        cx: &mut Context<Self>,
    ) -> Task<Option<SharedString>> {
        let Some(id) = self.database_shown().cloned() else {
            return Task::ready(None);
        };
        let values = lane.and_then(|(column, lane)| {
            let value = column.value_for_new_card(&lane)?;
            Some(vec![DatabaseCreateRowInitialValue { column, value }])
        });
        let created = self
            .writer
            .run(move |core, window| databases_create_row(core, window, id, values));
        let epoch = self.epoch;
        cx.spawn(async move |collections, cx| {
            let created = created.await.unwrap_or_else(|_| Err(STOPPED.to_owned()));
            let shown = collections.update(cx, |collections, cx| {
                cx.notify();
                match created {
                    Ok(created) if collections.epoch == epoch => {
                        let path = SharedString::from(created.note_path);
                        collections.error = None;
                        collections.selected_row = Some(path.clone());
                        collections.rows.put_first(created.row);
                        Some(path)
                    }
                    Ok(_) => None,
                    Err(error) => {
                        collections.error = Some(error.into());
                        None
                    }
                }
            });
            shown.unwrap_or_else(|error| {
                tracing::debug!(%error, "the collection closed before the note was created");
                None
            })
        })
    }

    pub fn set_status_color(
        &mut self,
        status: String,
        color: Option<String>,
        cx: &mut Context<Self>,
    ) {
        let saved = self
            .writer
            .run(move |core, window| databases_status_color_set(core, window, status, color));
        cx.spawn(async move |collections, cx| {
            let saved = saved.await.unwrap_or_else(|_| Err(STOPPED.to_owned()));
            let shown = collections.update(cx, |collections, cx| {
                match saved {
                    Ok(colors) => collections.status_colors = Rc::new(colors),
                    Err(error) => collections.error = Some(error.into()),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the collection closed before the colour was saved");
            }
        })
        .detach();
    }

    pub fn create_database(
        &mut self,
        name: String,
        folder: String,
        view: NewDatabaseView,
        cx: &mut Context<Self>,
    ) -> Task<()> {
        let created = self.writer.run(move |core, window| {
            databases_create(core, window, name, Some(folder), None, None, view)
        });
        cx.spawn(async move |collections, cx| {
            let created = created.await.unwrap_or_else(|_| Err(STOPPED.to_owned()));
            let shown = collections.update(cx, |collections, cx| match created {
                Ok(created) => {
                    collections.error = None;
                    collections.announce(cx);
                    collections.open_database(&created.database.id, cx);
                }
                Err(error) => collections.set_error(Some(error.into()), cx),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the pane closed before the collection was created");
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_renamed_note_keeps_its_extension() {
        assert_eq!(renamed_file("Work/Plan.md", "Goals"), "Goals.md");
        assert_eq!(renamed_file("Work/v1.2.md", "v1.3"), "v1.3.md");
    }
}

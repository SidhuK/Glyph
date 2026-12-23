use std::{
    collections::{BTreeMap, BTreeSet},
    rc::Rc,
};

use glyph_core::{
    api::{
        DatabaseColumn, DatabaseLaneRenameRequest, NoteBatchResult, databases_lane_values,
        databases_rename_lane,
    },
    databases::board_sync::{rename_in_card_order, rename_in_lane_order},
};
use gpui::{Context, SharedString, Window};

use super::Collections;
use crate::{t, ui::TextPrompt};

const STOPPED: &str = "the lane could not be renamed";

struct LaneRename {
    database: String,
    view: String,
    updated_at: String,
    column: DatabaseColumn,
    lane: SharedString,
    values: Vec<String>,
}

#[derive(Debug, Default, PartialEq)]
struct LaneUse {
    values: Vec<String>,
    taken: BTreeSet<String>,
    cards: u32,
}

impl LaneUse {
    fn of(
        column: &DatabaseColumn,
        lane: &str,
        shown: Vec<String>,
        counts: BTreeMap<String, u32>,
    ) -> Self {
        let mut used = Self {
            taken: shown.into_iter().collect(),
            ..Self::default()
        };
        for (value, count) in counts {
            let Some(id) = column.lane_id_for_value(&value) else {
                continue;
            };
            if id == lane {
                used.values.push(value);
                used.cards += count;
            }
            used.taken.insert(id);
        }
        used
    }
}

fn failure_text(result: &NoteBatchResult) -> Option<SharedString> {
    let first = result.failures.first()?;
    let (changed, failed) = (result.changed_paths.len(), result.failures.len());
    Some(t!(
        "collections.laneRenamePartial",
        changed = changed,
        total = changed + failed,
        failed = failed,
        error = format!("{}: {}", first.path, first.error)
    ))
}

impl Collections {
    pub fn ask_lane_name(
        &mut self,
        lane: SharedString,
        label: SharedString,
        shown: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(active) = self.active.clone() else {
            return;
        };
        let Some(column) = active.group.clone() else {
            return;
        };
        let mut rename = LaneRename {
            database: active.database_id().to_owned(),
            view: active.view.id.clone(),
            updated_at: active.document.database.updated_at.clone(),
            column,
            lane,
            values: Vec::new(),
        };
        let (database, view) = (rename.database.clone(), rename.view.clone());
        let grouped = rename.column.clone();
        let counts = self
            .writer
            .run(move |core, window| databases_lane_values(core, window, database, view, grouped));
        cx.spawn_in(window, async move |collections, cx| {
            let counts = counts.await.unwrap_or_else(|_| Err(STOPPED.to_owned()));
            let asked = collections.update_in(cx, |collections, window, cx| match counts {
                Ok(counts) => {
                    let used = LaneUse::of(&rename.column, &rename.lane, shown, counts);
                    rename.values.clone_from(&used.values);
                    Self::prompt_lane_name(Rc::new(rename), used, label, window, cx);
                }
                Err(error) => collections.set_lane_error(Some(error.into()), cx),
            });
            if let Err(error) = asked {
                tracing::debug!(%error, "the collection closed before its lane was renamed");
            }
        })
        .detach();
    }

    fn prompt_lane_name(
        rename: Rc<LaneRename>,
        used: LaneUse,
        label: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let prompt = TextPrompt {
            title: t!("collections.laneRenameTitle"),
            description: t!("collections.laneRenameScope", count = used.cards),
            value: label,
            placeholder: SharedString::default(),
            confirm: t!("collections.laneRenameConfirm"),
            cancel: t!("collections.laneRenameCancel"),
        };
        let (checked, collections) = (rename.clone(), cx.entity().downgrade());
        let check = move |name: &str| {
            let id = checked.column.lane_id_for_value(name).unwrap_or_default();
            let is_taken = id != checked.lane.as_ref() && used.taken.contains(&id);
            match is_taken {
                true => Err(t!("collections.laneRenameExists", name = id)),
                false => Ok(id),
            }
        };
        prompt.open(window, cx, check, move |to, _, cx| {
            if to.is_empty() || to == rename.lane.as_ref() {
                return;
            }
            let renamed = collections.update(cx, |collections, cx| {
                collections.rename_lane(&rename, to, cx);
            });
            if let Err(error) = renamed {
                tracing::debug!(%error, "the collection closed before its lane was renamed");
            }
        });
    }

    fn rename_lane(&mut self, rename: &Rc<LaneRename>, to: String, cx: &mut Context<Self>) {
        self.lane_error = None;
        cx.notify();
        if rename.values.is_empty() {
            return self.rename_saved_lane(rename, &to, NoteBatchResult::default(), cx);
        }
        let value = rename.column.lane_value(&to).value_text;
        let request = DatabaseLaneRenameRequest {
            database_id: rename.database.clone(),
            view_id: rename.view.clone(),
            column: rename.column.clone(),
            from_values: rename.values.clone(),
            to_value: value.unwrap_or_else(|| to.clone()),
            expected_space: self.context.space.to_string(),
            expected_updated_at: rename.updated_at.clone(),
        };
        let flushed = self.context.saves.flush(cx);
        let (writer, rename) = (self.writer.clone(), rename.clone());
        cx.spawn(async move |collections, cx| {
            let renamed = match flushed.await {
                Ok(()) => writer
                    .run(move |core, window| databases_rename_lane(core, window, request))
                    .await
                    .unwrap_or_else(|_| Err(STOPPED.to_owned())),
                Err(error) => Err(error),
            };
            let shown = collections.update(cx, |collections, cx| match renamed {
                Ok(result) => {
                    let failure = failure_text(&result);
                    if failure.is_none() || !result.changed_paths.is_empty() {
                        collections.rename_saved_lane(&rename, &to, result, cx);
                    }
                    collections.set_lane_error(failure, cx);
                }
                Err(error) => collections.set_lane_error(Some(error.into()), cx),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the collection closed before its lane was renamed");
            }
        })
        .detach();
    }

    fn rename_saved_lane(
        &mut self,
        rename: &LaneRename,
        to: &str,
        result: NoteBatchResult,
        cx: &mut Context<Self>,
    ) {
        let is_shown = self
            .active
            .as_ref()
            .is_some_and(|active| active.view.id == rename.view);
        if !is_shown {
            return;
        }
        let (column, from, to) = (rename.column.id.clone(), rename.lane.clone(), to.to_owned());
        self.change_view(
            move |view| {
                let keeps = !result.failures.is_empty();
                if let Some(order) = view.board_lane_order.get_mut(&column) {
                    *order = rename_in_lane_order(order, &from, &to, keeps);
                }
                if let Some(order) = view.board_card_order.get_mut(&column) {
                    *order = rename_in_card_order(order, &from, &to, &result.changed_paths);
                }
            },
            cx,
        );
        self.reload(cx);
    }
}

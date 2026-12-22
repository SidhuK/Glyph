use std::collections::BTreeMap;

use glyph_core::{
    Core,
    api::{
        DatabaseDocument, DatabaseQueryResult, DatabaseSummary, databases_get, databases_list,
        databases_query_rows, databases_status_colors_get, interface_state_load,
    },
    databases::views::{selected_database_id, selected_view_id},
};

pub struct Wanted {
    pub database: Option<String>,
    pub view: Option<String>,
    pub rows: u32,
}

pub struct Loaded {
    pub summaries: Vec<DatabaseSummary>,
    pub status_colors: BTreeMap<String, String>,
    pub shown: Option<Shown>,
}

pub struct Shown {
    pub document: DatabaseDocument,
    pub view: String,
    pub rows: DatabaseQueryResult,
}

impl Loaded {
    pub fn read(core: &Core, window: &str, wanted: Wanted) -> Result<Self, String> {
        let summaries = databases_list(core, window)?;
        let status_colors = databases_status_colors_get(core, window)?;
        let remembered = interface_state_load(core).unwrap_or_else(|error| {
            tracing::error!(%error, "could not read the last opened collection");
            Default::default()
        });
        let database = selected_database_id(
            &summaries,
            wanted.database.as_deref(),
            None,
            remembered.selected_database_id.as_deref(),
        );
        let shown = match database {
            Some(id) => {
                let document = databases_get(core, window, id.to_owned())?;
                let last = remembered.selected_view_ids.get(id).map(String::as_str);
                let view = selected_view_id(&document.database.views, wanted.view.as_deref(), last)
                    .ok_or("the collection has no views")?
                    .to_owned();
                let rows = databases_query_rows(
                    core,
                    window,
                    id.to_owned(),
                    view.clone(),
                    None,
                    Some(wanted.rows),
                )?;
                Some(Shown {
                    document,
                    view,
                    rows,
                })
            }
            None => None,
        };
        Ok(Self {
            summaries,
            status_colors,
            shown,
        })
    }
}

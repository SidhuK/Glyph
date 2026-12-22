use glyph_core::{
    api::{DatabaseColumn, DatabaseDocument, DatabaseViewDefinition},
    databases::columns::columns_with_available_properties,
};

const BOARD: &str = "board";

#[derive(Clone, Debug, PartialEq)]
pub struct ActiveView {
    pub document: DatabaseDocument,
    pub view: DatabaseViewDefinition,
    pub columns: Vec<DatabaseColumn>,
    pub group_columns: Vec<DatabaseColumn>,
    pub group: Option<DatabaseColumn>,
}

impl ActiveView {
    pub fn of(document: DatabaseDocument, view_id: &str) -> Option<Self> {
        let views = &document.database.views;
        let view = views.iter().find(|view| view.id == view_id)?.clone();
        let columns =
            columns_with_available_properties(&view.columns, &document.available_properties);
        let is_board = view.layout == BOARD;
        let groups = |column: &&DatabaseColumn| match is_board {
            true => column.can_group_board(),
            false => column.can_group_table(),
        };
        let group_columns: Vec<_> = columns.iter().filter(groups).cloned().collect();
        let wanted = view.grouping.as_ref().map(|group| &group.column_id);
        let group = group_columns
            .iter()
            .find(|column| Some(&column.id) == wanted)
            .or_else(|| group_columns.first().filter(|_| is_board))
            .cloned();
        Some(Self {
            document,
            view,
            columns,
            group_columns,
            group,
        })
    }

    pub fn is_board(&self) -> bool {
        self.view.layout == BOARD
    }

    pub fn database_id(&self) -> &str {
        &self.document.database.id
    }

    pub fn name(&self) -> &str {
        &self.document.database.name
    }

    pub fn is_filtered(&self) -> bool {
        !self.view.filters.is_empty() || !self.view.search.trim().is_empty()
    }

    pub fn queries_like(&self, other: &Self) -> bool {
        self.document.database.source == other.document.database.source
            && self.view.id == other.view.id
            && self.view.search == other.view.search
            && self.view.filters == other.view.filters
            && self.view.sorts == other.view.sorts
    }
}

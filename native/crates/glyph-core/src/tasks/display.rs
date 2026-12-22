use serde::{Deserialize, Serialize};

use crate::string_enum::string_enum;

string_enum! {
    pub enum TaskGroupBy {
        Note => "note",
        Status => "status",
        Due => "due",
        Priority => "priority",
        Tag => "tag",
        None => "none",
    } default Note
}

string_enum! {
    pub enum TaskOrderBy {
        Note => "note",
        Due => "due",
        Priority => "priority",
        Title => "title",
    } default Note
}

string_enum! {
    pub enum TaskLayout {
        List => "list",
        Board => "board",
    } default List
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskDisplay {
    pub group_by: TaskGroupBy,
    pub order_by: TaskOrderBy,
    pub show_subtasks: bool,
    pub include_done: bool,
    pub layout: TaskLayout,
}

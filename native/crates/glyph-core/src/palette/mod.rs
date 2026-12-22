mod candidates;
mod groups;
mod move_note;
mod query;
mod rank;
mod resting;
mod results;
mod search;
mod snippet;

pub use groups::{palette_actions, PaletteActionsInput};
pub use move_note::{move_folders, move_results, MoveFolder};
pub use query::{
    build_search_query, parse_palette_query, parse_search_query, split_scope_prefix, PaletteQuery,
    PaletteScope,
};
pub use rank::{rank_palette_result, step_palette_choice, step_palette_selection};
pub use results::{palette_results, PaletteInput, PaletteMode, PaletteSources};
pub use search::{palette_search, PaletteMatches};
pub use snippet::{label_matches, snippet_parts, SnippetPart};

use crate::shortcuts::CommandCategory;
use crate::string_enum::string_enum;
use crate::workspace::tabs::TabId;

string_enum! {
    pub enum PaletteResultKind {
        Command => "command",
        OpenTab => "open-tab",
        Note => "note",
        Content => "content",
        Setting => "setting",
        Folder => "folder",
        Tag => "tag",
        Person => "person",
        Database => "database",
        Template => "template",
        Action => "action",
        Destination => "destination",
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PaletteCommand {
    pub id: String,
    pub label: String,
    pub category: Option<CommandCategory>,
    pub category_label: String,
    pub search_terms: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PaletteTarget {
    Command(String),
    Setting(&'static str),
    Tab(TabId),
    Note(String),
    Folder(String),
    Tag(String),
    Person(String),
    Database(String),
    Template(String),
    MoveTo(String),
    CreateFolder,
    CreateNote(String),
    AskAi(String),
    SearchText(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContentMatch {
    pub snippet: String,
    pub index: Option<u32>,
    pub line: Option<u32>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PaletteResult {
    pub id: String,
    pub kind: PaletteResultKind,
    pub target: PaletteTarget,
    pub label: String,
    pub description: Option<String>,
    pub full_folder: Option<String>,
    pub category: String,
    pub keywords: Vec<String>,
    pub is_enabled: bool,
    pub is_checked: Option<bool>,
    pub trailing: Option<String>,
    pub group: Option<String>,
    pub preview_path: Option<String>,
    pub content: Option<ContentMatch>,
    pub search_query: Option<String>,
    pub match_count: usize,
    pub open_tab: Option<TabId>,
    rank_boost: i32,
    is_shown_before_typing: bool,
}

impl PaletteResult {
    fn new(
        id: String,
        kind: PaletteResultKind,
        target: PaletteTarget,
        label: String,
        category: String,
    ) -> Self {
        Self {
            id,
            kind,
            target,
            label,
            description: None,
            full_folder: None,
            category,
            keywords: Vec::new(),
            is_enabled: true,
            is_checked: None,
            trailing: None,
            group: None,
            preview_path: None,
            content: None,
            search_query: None,
            match_count: 0,
            open_tab: None,
            rank_boost: 0,
            is_shown_before_typing: false,
        }
    }
}

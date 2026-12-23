pub mod calendar;
pub mod checklists;
pub mod commands;
pub mod db;
pub mod frontmatter;
pub(crate) mod health;
pub mod helpers;
pub mod indexer;
pub mod links;
pub mod paths;
pub mod properties;
pub mod relationships;
mod relink;
pub mod schema;
pub mod search_advanced;
pub mod search_hybrid;
pub mod search_matches;
mod search_text;
pub mod tags;
pub mod types;
pub mod unlinked_mentions;

pub use db::open_db;
#[cfg(test)]
pub(crate) use indexer::people_mentions_as_tags_test_lock;
#[cfg(test)]
pub(crate) use indexer::TempSpace;
pub use indexer::{
    index_note, people_mentions_as_tags_enabled, remove_note, set_people_mentions_as_tags_enabled,
};
pub(crate) use indexer::{
    index_note_with_conn, is_indexed_as_on_disk, remove_note_with_conn, sync,
};
pub use types::IndexProgress;

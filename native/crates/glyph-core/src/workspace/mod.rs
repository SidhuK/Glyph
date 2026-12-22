pub mod links;
pub mod session;
pub mod split_layout;
pub mod tabs;

pub use links::{markdown_link_open, wiki_link_open, LinkOpenError, LinkPlace, LinkedFile};
pub use session::{
    restorable_workspace_session, workspace_session_load, workspace_session_save,
    RestorableSession, SessionTab, SessionTabKind, WorkspaceSession,
};
pub use split_layout::{SplitBranch, SplitDirection, SplitEdge, SplitNode, PRIMARY_EDITOR_PANE_ID};
pub use tabs::{TabContent, TabDrop, TabId, WorkspacePane, WorkspaceTab, WorkspaceTabs};

pub const ACTIVITY_TIMELINE_TAB_ID: &str = "__glyph_activity_timeline__";
pub const INBOX_TAB_ID: &str = "__glyph_inbox__";
pub const ARCHIVE_TAB_ID: &str = "__glyph_archive__";
pub const SPACE_CONNECTIONS_TAB_ID: &str = "__glyph_space_connections__";
pub const AGENT_VIEW_TAB_ID: &str = "__glyph_agent_view__";

pub fn is_notes_home(tab_target: Option<&str>, folio_mode: bool) -> bool {
    match tab_target {
        Some(target) => target == ACTIVITY_TIMELINE_TAB_ID,
        None => folio_mode,
    }
}

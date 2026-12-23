use glyph_core::{
    rel_path::is_same_or_inside,
    space_changes::PathChange,
    workspace::{
        ACTIVITY_TIMELINE_TAB_ID, AGENT_VIEW_TAB_ID, ARCHIVE_TAB_ID, INBOX_TAB_ID,
        RestorableSession, SPACE_CONNECTIONS_TAB_ID, TabContent, WorkspaceTabs,
    },
};
use gpui::{Context, EventEmitter, SharedString};

use crate::{assets::IconName, t};

const DATABASES_TAB_ID: &str = "__glyph_databases__";
const TASKS_TAB_ID: &str = "__glyph_tasks__";

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Section {
    Agent,
    Inbox,
    Archive,
    AllNotes,
    Databases,
    Tasks,
    Connections,
}

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Location {
    Section(Section),
    File(SharedString),
}

impl Section {
    pub const ALL: [Self; 7] = [
        Self::Agent,
        Self::Inbox,
        Self::Archive,
        Self::AllNotes,
        Self::Databases,
        Self::Tasks,
        Self::Connections,
    ];

    pub fn title(self) -> SharedString {
        match self {
            Self::Agent => t!("sidebar.agent"),
            Self::Inbox => t!("sidebar.inbox"),
            Self::Archive => t!("sidebar.archive"),
            Self::AllNotes => t!("tabs.allNotes"),
            Self::Databases => t!("tabs.collections"),
            Self::Tasks => t!("sidebar.tasks"),
            Self::Connections => t!("sidebar.connections"),
        }
    }

    pub fn icon(self) -> IconName {
        match self {
            Self::Agent => IconName::AiBrain04Icon,
            Self::Inbox => IconName::InboxIcon,
            Self::Archive => IconName::Archive03Icon,
            Self::AllNotes => IconName::NoteIcon,
            Self::Databases => IconName::LibraryIcon,
            Self::Tasks => IconName::CheckmarkSquare02Icon,
            Self::Connections => IconName::ChartRelationshipIcon,
        }
    }

    pub const fn tab_id(self) -> &'static str {
        match self {
            Self::Agent => AGENT_VIEW_TAB_ID,
            Self::Inbox => INBOX_TAB_ID,
            Self::Archive => ARCHIVE_TAB_ID,
            Self::AllNotes => ACTIVITY_TIMELINE_TAB_ID,
            Self::Databases => DATABASES_TAB_ID,
            Self::Tasks => TASKS_TAB_ID,
            Self::Connections => SPACE_CONNECTIONS_TAB_ID,
        }
    }

    pub fn from_tab_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|section| section.tab_id() == id)
    }
}

impl Location {
    pub fn of(content: &TabContent) -> Option<Self> {
        match content {
            TabContent::Blank => None,
            TabContent::File(path) => Some(Self::File(path.clone().into())),
            TabContent::Special(id) => Section::from_tab_id(id).map(Self::Section),
        }
    }

    pub fn file(&self) -> Option<&SharedString> {
        match self {
            Self::File(path) => Some(path),
            Self::Section(_) => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavigationEvent {
    Moved(Option<Location>),
    Opened(SharedString),
    Renamed {
        from: SharedString,
        to: SharedString,
    },
    TabsChanged,
    JumpRequested(SharedString),
    LineRequested(SharedString),
    PageRequested(SharedString),
    DatabaseRequested,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SearchJump {
    pub path: SharedString,
    pub query: SharedString,
    pub match_index: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LineJump {
    pub path: SharedString,
    pub byte_offset: usize,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PageJump {
    pub path: SharedString,
    pub page: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DatabaseRequest {
    Open(SharedString),
    Create,
}

#[derive(Default)]
pub struct Navigation {
    tabs: WorkspaceTabs,
    jump: Option<SearchJump>,
    line: Option<LineJump>,
    page: Option<PageJump>,
    database: Option<(String, DatabaseRequest)>,
    peeked: Option<SharedString>,
}

impl EventEmitter<NavigationEvent> for Navigation {}

impl Navigation {
    pub fn tabs(&self) -> &WorkspaceTabs {
        &self.tabs
    }

    pub(super) fn restore(&mut self, session: &RestorableSession) {
        self.tabs.restore(session);
    }

    pub fn current(&self) -> Option<Location> {
        self.tabs
            .active_tab()
            .and_then(|tab| Location::of(&tab.content))
    }

    pub fn is_at(&self, section: Section) -> bool {
        self.current() == Some(Location::Section(section))
    }

    pub fn is_open(&self, location: &Location) -> bool {
        let tabs = self.tabs.tabs().iter();
        tabs.filter_map(|tab| Location::of(&tab.content))
            .any(|open| open == *location)
    }

    pub fn change<T>(
        &mut self,
        cx: &mut Context<Self>,
        change: impl FnOnce(&mut WorkspaceTabs) -> T,
    ) -> T {
        let (before, revision) = (self.current(), self.tabs.revision());
        let result = change(&mut self.tabs);
        if let Some(path) = self.tabs.take_opened_file() {
            cx.emit(NavigationEvent::Opened(path.into()));
        }
        let current = self.current();
        if current != before {
            self.peeked = None;
            cx.emit(NavigationEvent::Moved(current));
        }
        if self.tabs.revision() != revision {
            cx.emit(NavigationEvent::TabsChanged);
        }
        cx.notify();
        result
    }

    pub fn open(&mut self, location: Location, cx: &mut Context<Self>) {
        self.peeked = None;
        self.change(cx, |tabs| match location {
            Location::File(path) => {
                tabs.open_file(&path);
            }
            Location::Section(section) => tabs.open_special(section.tab_id()),
        });
    }

    pub fn peeked(&self) -> Option<&SharedString> {
        self.peeked.as_ref()
    }

    pub fn peek(&mut self, path: Option<SharedString>, cx: &mut Context<Self>) {
        if self.peeked != path {
            self.peeked = path;
            cx.notify();
        }
    }

    pub fn open_in_new_tab(&mut self, location: Location, cx: &mut Context<Self>) {
        let is_open = self.is_open(&location);
        if !is_open {
            self.change(cx, WorkspaceTabs::open_blank);
        }
        self.open(location, cx);
    }

    pub fn set_dirty(&mut self, path: &str, dirty: bool, cx: &mut Context<Self>) {
        if self.tabs.is_dirty(path) != dirty {
            self.tabs.set_dirty(path, dirty);
            cx.notify();
        }
    }

    pub fn focus_pane(&mut self, pane: &str, cx: &mut Context<Self>) {
        if self.tabs.focused_pane_id() != pane {
            self.change(cx, |tabs| tabs.focus_pane(pane));
        }
    }

    pub fn request_jump(&mut self, jump: SearchJump, cx: &mut Context<Self>) {
        let path = jump.path.clone();
        self.jump = Some(jump);
        self.open(Location::File(path.clone()), cx);
        cx.emit(NavigationEvent::JumpRequested(path));
    }

    pub fn take_jump(&mut self, path: &str) -> Option<SearchJump> {
        self.jump.take_if(|jump| jump.path == path)
    }

    pub fn request_line(&mut self, jump: LineJump, cx: &mut Context<Self>) {
        let path = jump.path.clone();
        self.line = Some(jump);
        self.open(Location::File(path.clone()), cx);
        cx.emit(NavigationEvent::LineRequested(path));
    }

    pub fn take_line(&mut self, path: &str) -> Option<LineJump> {
        self.line.take_if(|jump| jump.path == path)
    }

    pub fn request_page(&mut self, jump: PageJump, cx: &mut Context<Self>) {
        let path = jump.path.clone();
        self.page = Some(jump);
        self.open(Location::File(path.clone()), cx);
        cx.emit(NavigationEvent::PageRequested(path));
    }

    pub fn take_page(&mut self, path: &str) -> Option<PageJump> {
        self.page.take_if(|jump| jump.path == path)
    }

    pub fn request_database(&mut self, request: DatabaseRequest, cx: &mut Context<Self>) {
        self.database = Some((self.tabs.focused_pane_id().to_owned(), request));
        self.open(Location::Section(Section::Databases), cx);
        cx.emit(NavigationEvent::DatabaseRequested);
    }

    pub fn take_database_request(&mut self, pane: &str) -> Option<DatabaseRequest> {
        let taken = self.database.take_if(|(wanted, _)| wanted == pane)?;
        Some(taken.1)
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        self.change(cx, WorkspaceTabs::go_back);
    }

    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        self.change(cx, WorkspaceTabs::go_forward);
    }

    pub fn follow(&mut self, path_change: &PathChange, cx: &mut Context<Self>) {
        match path_change {
            PathChange::Remove { path, recursive } => {
                self.change(cx, |tabs| tabs.remove_path(path, *recursive));
            }
            PathChange::Rename {
                from,
                to,
                recursive,
            } => {
                let open = self.tabs.tabs().iter();
                let moved: Vec<String> = open
                    .filter_map(|tab| tab.content.file_path())
                    .filter(|path| *path == from || (*recursive && is_same_or_inside(path, from)))
                    .map(str::to_owned)
                    .collect();
                for old in moved {
                    let new = format!("{to}{}", &old[from.len()..]);
                    cx.emit(NavigationEvent::Renamed {
                        from: old.into(),
                        to: new.into(),
                    });
                }
                self.change(cx, |tabs| tabs.rename_path(from, to, *recursive));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::*;

    fn file(name: &'static str) -> Location {
        Location::File(name.into())
    }

    #[gpui::test]
    fn sections_and_files_share_the_tabs(cx: &mut TestAppContext) {
        let navigation = cx.new(|_| Navigation::default());
        navigation.update(cx, |navigation, cx| {
            navigation.open(file("a.md"), cx);
            navigation.open(file("b.md"), cx);
            navigation.go_back(cx);
            assert_eq!(navigation.current(), Some(file("a.md")));
            navigation.go_forward(cx);
            assert_eq!(navigation.current(), Some(file("b.md")));
            navigation.open_in_new_tab(Location::Section(Section::Tasks), cx);
            assert!(navigation.is_at(Section::Tasks));
            assert!(navigation.is_open(&file("b.md")));
            assert_eq!(navigation.tabs().tabs().len(), 2);
        });
    }

    #[gpui::test]
    fn open_files_follow_a_renamed_folder(cx: &mut TestAppContext) {
        let navigation = cx.new(|_| Navigation::default());
        let events = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
        let seen = events.clone();
        cx.update(|cx| {
            cx.subscribe(&navigation, move |_, event: &NavigationEvent, _| {
                seen.borrow_mut().push(event.clone());
            })
            .detach();
        });
        navigation.update(cx, |navigation, cx| {
            navigation.open(file("Old/a.md"), cx);
            let change = PathChange::Rename {
                from: "Old".into(),
                to: "New".into(),
                recursive: true,
            };
            navigation.follow(&change, cx);
            assert_eq!(navigation.current(), Some(file("New/a.md")));
        });
        let renamed = NavigationEvent::Renamed {
            from: "Old/a.md".into(),
            to: "New/a.md".into(),
        };
        assert!(events.borrow().contains(&renamed));
    }
}

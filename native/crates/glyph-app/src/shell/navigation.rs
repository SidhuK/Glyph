use gpui::{Context, EventEmitter, SharedString};

use crate::t;

const HISTORY_LIMIT: usize = 100;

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
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum NavigationEvent {
    Moved(Option<Location>),
}

#[derive(Default)]
pub struct Navigation {
    current: Option<Location>,
    back: Vec<Location>,
    forward: Vec<Location>,
}

impl EventEmitter<NavigationEvent> for Navigation {}

impl Navigation {
    pub fn current(&self) -> Option<&Location> {
        self.current.as_ref()
    }

    pub fn is_at(&self, section: Section) -> bool {
        self.current == Some(Location::Section(section))
    }

    pub fn can_go_back(&self) -> bool {
        !self.back.is_empty()
    }

    pub fn can_go_forward(&self) -> bool {
        !self.forward.is_empty()
    }

    fn moved(&self, cx: &mut Context<Self>) {
        cx.emit(NavigationEvent::Moved(self.current.clone()));
        cx.notify();
    }

    pub fn open(&mut self, location: Location, cx: &mut Context<Self>) {
        if self.current.as_ref() == Some(&location) {
            return;
        }
        if let Some(previous) = self.current.replace(location) {
            self.back.push(previous);
            let surplus = self.back.len().saturating_sub(HISTORY_LIMIT);
            self.back.drain(..surplus);
        }
        self.forward.clear();
        self.moved(cx);
    }

    pub fn go_back(&mut self, cx: &mut Context<Self>) {
        if let Some(location) = self.back.pop() {
            self.forward.extend(self.current.replace(location));
            self.moved(cx);
        }
    }

    pub fn go_forward(&mut self, cx: &mut Context<Self>) {
        if let Some(location) = self.forward.pop() {
            self.back.extend(self.current.replace(location));
            self.moved(cx);
        }
    }

    pub fn close(&mut self, cx: &mut Context<Self>) {
        if self.current.take().is_some() {
            self.back.clear();
            self.forward.clear();
            self.moved(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use gpui::{AppContext as _, TestAppContext};

    use super::*;

    #[gpui::test]
    fn history_follows_opened_places(cx: &mut TestAppContext) {
        let navigation = cx.new(|_| Navigation::default());
        let file = |name: &'static str| Location::File(name.into());
        navigation.update(cx, |navigation, cx| {
            navigation.open(file("a.md"), cx);
            navigation.open(Location::Section(Section::Tasks), cx);
            navigation.open(Location::Section(Section::Tasks), cx);
            navigation.go_back(cx);
            assert_eq!(navigation.current(), Some(&file("a.md")));
            assert!(!navigation.can_go_back());
            navigation.go_forward(cx);
            assert!(navigation.is_at(Section::Tasks));
            navigation.go_back(cx);
            navigation.open(file("b.md"), cx);
            assert!(!navigation.can_go_forward());
            navigation.close(cx);
            assert_eq!(navigation.current(), None);
        });
    }
}

use std::{collections::HashMap, hash::Hash};

use glyph_core::workspace::WorkspaceTabs;
use gpui::{AnyView, SharedString};

use super::Location;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(super) struct ViewKey {
    pub location: Location,
    pub pane: Option<SharedString>,
}

impl ViewKey {
    pub fn new(location: Location, pane: &str) -> Self {
        let pane = match location {
            Location::File(_) => None,
            Location::Section(_) => Some(pane.to_owned().into()),
        };
        Self { location, pane }
    }

    pub fn file(path: SharedString) -> Self {
        Self {
            location: Location::File(path),
            pane: None,
        }
    }

    pub fn is_file(&self) -> bool {
        matches!(self.location, Location::File(_))
    }

    pub fn open_in(tabs: &WorkspaceTabs) -> Vec<Self> {
        let tabs = tabs.tabs().iter();
        tabs.filter_map(|tab| Some(Self::new(Location::of(&tab.content)?, &tab.pane_id)))
            .collect()
    }
}

pub struct ViewCache<K> {
    views: HashMap<K, Option<AnyView>>,
}

impl<K> Default for ViewCache<K> {
    fn default() -> Self {
        Self {
            views: HashMap::new(),
        }
    }
}

impl<K: Eq + Hash> ViewCache<K> {
    pub fn get(&mut self, key: K, build: impl FnOnce() -> Option<AnyView>) -> Option<AnyView> {
        self.views.entry(key).or_insert_with(build).clone()
    }

    pub fn any(&self, is_wanted: impl Fn(&K) -> bool) -> bool {
        self.views.keys().any(is_wanted)
    }

    pub fn retain(&mut self, keep: impl Fn(&K) -> bool) {
        self.views.retain(|key, _| keep(key));
    }

    pub fn rename(&mut self, from: &K, to: K) {
        if let Some(view) = self.views.remove(from) {
            self.views.insert(to, view);
        }
    }
}

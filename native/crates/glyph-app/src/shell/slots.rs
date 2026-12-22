use std::{collections::HashMap, hash::Hash};

use gpui::AnyView;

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

    pub fn retain(&mut self, keep: impl Fn(&K) -> bool) {
        self.views.retain(|key, _| keep(key));
    }
}

use super::catalog_entries::SETTINGS_SEARCH_IDS;
use crate::string_enum::string_enum;
use crate::text_order::compare_alphabetic;
use crate::ui_text::UiText;

string_enum! {
    pub enum SettingsTab {
        General => "general",
        Appearance => "appearance",
        Typography => "typography",
        Sidebar => "sidebar",
        Folio => "folio",
        Editor => "editor",
        Shortcuts => "shortcuts",
        About => "about",
        Developer => "developer",
        Space => "space",
        Attachments => "attachments",
        Git => "git",
        Ai => "ai",
        Experimental => "experimental",
    } default General
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SettingsTabGroup {
    pub id: &'static str,
    pub heading_key: &'static str,
    pub tabs: &'static [SettingsTab],
}

pub const SETTINGS_TAB_GROUPS: [SettingsTabGroup; 3] = [
    SettingsTabGroup {
        id: "application",
        heading_key: "nav.groupApplication",
        tabs: &[
            SettingsTab::General,
            SettingsTab::Appearance,
            SettingsTab::Typography,
            SettingsTab::Sidebar,
            SettingsTab::Folio,
            SettingsTab::Editor,
            SettingsTab::Shortcuts,
            SettingsTab::About,
            SettingsTab::Developer,
        ],
    },
    SettingsTabGroup {
        id: "workspace",
        heading_key: "nav.groupWorkspace",
        tabs: &[
            SettingsTab::Space,
            SettingsTab::Attachments,
            SettingsTab::Git,
            SettingsTab::Ai,
        ],
    },
    SettingsTabGroup {
        id: "experimental",
        heading_key: "nav.groupLabs",
        tabs: &[SettingsTab::Experimental],
    },
];

impl SettingsTab {
    pub fn label(self, text: &dyn UiText) -> String {
        text.text(&format!("settings.search:tabs.{self}"), &[])
    }

    pub fn search_id(self) -> String {
        format!("{self}-settings")
    }
}

pub fn settings_tab_of(search_id: &str) -> Option<SettingsTab> {
    SETTINGS_SEARCH_IDS
        .iter()
        .find(|(id, _)| *id == search_id)
        .map(|(_, tab)| *tab)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsSearchEntry {
    pub id: String,
    pub tab: SettingsTab,
    pub tab_label: String,
    pub title: String,
    pub section: Option<String>,
    pub description: Option<String>,
    pub keywords: Vec<String>,
}

impl SettingsSearchEntry {
    fn load(id: String, tab: SettingsTab, base: &str, text: &dyn UiText) -> Self {
        let field = |name: &str| text.optional_text(&format!("{base}.{name}"));
        Self {
            tab,
            tab_label: tab.label(text),
            title: field("title").unwrap_or_else(|| id.clone()),
            section: field("section"),
            description: field("description"),
            keywords: text.list(&format!("{base}.keywords")),
            id,
        }
    }

    pub fn for_setting(id: &str, tab: SettingsTab, text: &dyn UiText) -> Self {
        let base = format!("settings.search:entries.{id}");
        Self::load(id.to_string(), tab, &base, text)
    }

    fn for_tab(tab: SettingsTab, text: &dyn UiText) -> Self {
        let base = format!("settings.search:tabEntry.{tab}");
        Self::load(tab.search_id(), tab, &base, text)
    }

    fn own_text(&self) -> String {
        let mut own = vec![self.title.as_str()];
        own.extend(self.description.as_deref());
        own.extend(self.keywords.iter().map(String::as_str));
        own.join(" ").to_lowercase()
    }

    fn searchable_text(&self) -> String {
        let section = self.section.as_deref().unwrap_or_default();
        let placement = format!("{section} {}", self.tab_label).to_lowercase();
        format!("{} {placement}", self.own_text())
    }

    fn distance(&self, query: &str) -> u8 {
        let title = self.title.to_lowercase();
        let section = self.section.as_deref().unwrap_or_default().to_lowercase();
        if title == query {
            0
        } else if title.starts_with(query) {
            1
        } else if title.contains(query) {
            2
        } else if section.contains(query) {
            3
        } else {
            4
        }
    }
}

pub fn settings_search_entries(text: &dyn UiText) -> Vec<SettingsSearchEntry> {
    SETTINGS_TAB_GROUPS
        .iter()
        .flat_map(|group| group.tabs)
        .map(|tab| SettingsSearchEntry::for_tab(*tab, text))
        .chain(
            SETTINGS_SEARCH_IDS
                .iter()
                .map(|(id, tab)| SettingsSearchEntry::for_setting(id, *tab, text)),
        )
        .collect()
}

fn tokens(query: &str) -> Vec<String> {
    query
        .to_lowercase()
        .split_whitespace()
        .map(str::to_string)
        .collect()
}

pub fn search_settings(entries: &[SettingsSearchEntry], query: &str) -> Vec<SettingsSearchEntry> {
    let query = query.trim().to_lowercase();
    let tokens = tokens(&query);
    if tokens.is_empty() {
        return Vec::new();
    }
    let mut matches: Vec<SettingsSearchEntry> = entries
        .iter()
        .filter(|entry| {
            let text = entry.searchable_text();
            tokens.iter().all(|token| text.contains(token))
        })
        .cloned()
        .collect();
    matches.sort_by(|left, right| {
        left.distance(&query)
            .cmp(&right.distance(&query))
            .then_with(|| compare_alphabetic(&left.title, &right.title))
    });
    matches
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsSearchFilter {
    pub tokens: Vec<String>,
    pub matches: Vec<SettingsSearchEntry>,
}

impl SettingsSearchFilter {
    pub fn new(
        entries: &[SettingsSearchEntry],
        query: &str,
        is_tab_visible: impl Fn(SettingsTab) -> bool,
    ) -> Option<Self> {
        let tokens = tokens(query);
        if tokens.is_empty() {
            return None;
        }
        let mut matches = search_settings(entries, query);
        matches.retain(|entry| is_tab_visible(entry.tab));
        Some(Self { tokens, matches })
    }

    pub fn has_tab(&self, tab: SettingsTab) -> bool {
        self.matches.iter().any(|entry| entry.tab == tab)
    }

    pub fn pane_matches(&self, tab: SettingsTab) -> Vec<&SettingsSearchEntry> {
        let has_every_token = |text: &str| {
            self.tokens
                .iter()
                .all(|token| text.contains(token.as_str()))
        };
        let is_pane_name_search = self
            .matches
            .iter()
            .find(|entry| entry.tab == tab)
            .is_some_and(|entry| has_every_token(&entry.tab_label.to_lowercase()));
        self.matches
            .iter()
            .filter(|entry| {
                entry.tab == tab
                    && entry.id != tab.search_id()
                    && (!is_pane_name_search || has_every_token(&entry.own_text()))
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashSet;

    use super::*;
    use crate::ui_text::EnglishText;

    #[test]
    fn titles_rank_ahead_of_other_matches() {
        let entries = settings_search_entries(&EnglishText);
        let ids: HashSet<&str> = entries.iter().map(|entry| entry.id.as_str()).collect();
        assert_eq!(ids.len(), entries.len());
        assert!(entries.iter().all(|entry| entry.title != entry.id));
        let found = search_settings(&entries, " Dark THEME ");
        assert_eq!(found[0].id, "appearance-dark-theme");
        assert!(search_settings(&entries, "  ").is_empty());
    }

    #[test]
    fn a_pane_name_shows_only_its_own_matching_rows() {
        let entries = settings_search_entries(&EnglishText);
        let filter = SettingsSearchFilter::new(&entries, "theme", |_| true).unwrap();
        assert!(filter.has_tab(SettingsTab::Appearance));
        assert!(!filter.pane_matches(SettingsTab::Appearance).is_empty());
        assert!(SettingsSearchFilter::new(&entries, "", |_| true).is_none());
        let editor = SettingsSearchFilter::new(&entries, "editor", |_| true).unwrap();
        assert!(editor
            .pane_matches(SettingsTab::Editor)
            .iter()
            .all(|entry| entry.own_text().contains("editor")));
    }
}

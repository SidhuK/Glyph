use gpui::{App, Global, SharedString};

use super::catalog::{AppearanceCatalog, is_emoji};
use crate::{i18n::translate, t};

const RECENT_LIMIT: usize = 16;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PickerMode {
    #[default]
    Icons,
    Emoji,
}

#[derive(Clone, Debug, PartialEq)]
pub struct PickerOption {
    pub id: SharedString,
    pub label: SharedString,
}

pub struct PickerGroup {
    pub label: Option<SharedString>,
    pub options: Vec<PickerOption>,
}

#[derive(Default)]
pub struct RecentIcons(pub Vec<SharedString>);

impl Global for RecentIcons {}

impl RecentIcons {
    pub fn remember(id: SharedString, cx: &mut App) {
        let recents = &mut cx.default_global::<Self>().0;
        recents.retain(|recent| *recent != id);
        recents.insert(0, id);
        recents.truncate(RECENT_LIMIT);
    }
}

fn option(id: &str, mode: PickerMode) -> Option<PickerOption> {
    let catalog = AppearanceCatalog::get();
    let (id, label) = match mode {
        PickerMode::Emoji if is_emoji(id) => {
            catalog.emoji(id).map(|emoji| (&emoji.id, &emoji.label))?
        }
        PickerMode::Icons if !is_emoji(id) => {
            catalog.icon(id).map(|icon| (&icon.id, &icon.label))?
        }
        _ => return None,
    };
    Some(PickerOption {
        id: id.clone(),
        label: label.clone(),
    })
}

fn sections(mode: PickerMode) -> Vec<(SharedString, Vec<PickerOption>)> {
    let catalog = AppearanceCatalog::get();
    let text =
        |group: &str, id: &str| translate(&format!("appearancePicker.{group}.{id}"), None, &[]);
    match mode {
        PickerMode::Icons => catalog
            .categories
            .iter()
            .map(|category| {
                let icons = catalog
                    .icons
                    .iter()
                    .filter(|icon| icon.category == *category);
                let options = icons.map(|icon| PickerOption {
                    id: icon.id.clone(),
                    label: icon.label.clone(),
                });
                (text("categories", category), options.collect())
            })
            .collect(),
        PickerMode::Emoji => catalog
            .emoji_groups
            .iter()
            .map(|group| {
                let options = group.options.iter().map(|emoji| PickerOption {
                    id: emoji.id.clone(),
                    label: emoji.label.clone(),
                });
                (text("emojiGroups", &group.id), options.collect())
            })
            .collect(),
    }
}

pub fn picker_groups(mode: PickerMode, query: &str, recents: &[SharedString]) -> Vec<PickerGroup> {
    let query = query.trim().to_lowercase();
    let sections = sections(mode)
        .into_iter()
        .filter(|(_, options)| !options.is_empty());
    if !query.is_empty() {
        let options = sections
            .flat_map(|(label, options)| {
                let whole_section = label.to_lowercase().contains(&query);
                let query = query.clone();
                options.into_iter().filter(move |option| {
                    whole_section
                        || option.id.contains(&query)
                        || option.label.to_lowercase().contains(&query)
                })
            })
            .collect();
        return vec![PickerGroup {
            label: None,
            options,
        }];
    }
    let recent: Vec<_> = recents.iter().filter_map(|id| option(id, mode)).collect();
    let recent = (!recent.is_empty()).then(|| PickerGroup {
        label: Some(t!("appearancePicker.recent")),
        options: recent,
    });
    recent
        .into_iter()
        .chain(sections.map(|(label, options)| PickerGroup {
            label: Some(label),
            options,
        }))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn searching_flattens_groups_and_recents_come_first() {
        let recents = ["alien".into(), "🚀".into()];
        let browsing = picker_groups(PickerMode::Icons, "", &recents);
        assert_eq!(browsing[0].options.len(), 1);
        assert_eq!(browsing[0].options[0].id, "alien");
        assert!(browsing.len() > 5);
        let found = picker_groups(PickerMode::Emoji, "Rocket", &recents);
        assert_eq!(found.len(), 1);
        assert!(found[0].options.iter().any(|option| option.id == "🚀"));
        assert!(
            picker_groups(PickerMode::Icons, "zzzz", &[])[0]
                .options
                .is_empty()
        );
    }
}

mod entries;

use gpui::{Hsla, SharedString};

use self::entries::{
    blocks, callouts, embeds, field_with_value, headings, highlights, lists, math, task_field,
    text_colors,
};
use crate::{
    assets::IconName,
    commands::Command,
    editor::Paint,
    t,
    theme::{Theme, color::fade},
    ui::{Glyph, Icon},
};

const TONE_FILL: f32 = 14.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TaskField {
    Due,
    Priority,
    Status,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SlashAction {
    Run(Command),
    Paint(Paint),
    Embed {
        language: &'static str,
        text: &'static str,
    },
    Contents,
    Math {
        display: bool,
    },
    Template,
    Field {
        field: TaskField,
        query: String,
    },
}

#[derive(Clone, Debug)]
pub struct Tile {
    pub glyph: Glyph,
    pub ink: Option<Hsla>,
    pub fill: Option<Hsla>,
}

impl From<IconName> for Tile {
    fn from(icon: IconName) -> Self {
        Self {
            glyph: Glyph::from(Icon::new(icon)),
            ink: None,
            fill: None,
        }
    }
}

impl Tile {
    fn toned(icon: IconName, tone: Hsla) -> Self {
        Self {
            ink: Some(tone),
            fill: Some(fade(tone, TONE_FILL)),
            ..Self::from(icon)
        }
    }

    fn letter(ink: Option<Hsla>, fill: Option<Hsla>) -> Self {
        Self {
            glyph: Glyph::Letter { ink, fill: None },
            ink: None,
            fill,
        }
    }
}

#[derive(Clone, Debug)]
pub struct SlashItem {
    pub title: SharedString,
    pub tile: Tile,
    pub shortcut: Option<&'static str>,
    pub action: SlashAction,
    keywords: &'static [&'static str],
    name: &'static str,
}

#[derive(Clone, Debug)]
pub enum SlashEntry {
    Item {
        item: SlashItem,
        section: bool,
    },
    Group {
        title: SharedString,
        tile: Tile,
        items: Vec<SlashItem>,
        section: bool,
    },
    Found {
        item: SlashItem,
        group: Option<SharedString>,
    },
}

fn item(
    title: SharedString,
    tile: impl Into<Tile>,
    keywords: &'static [&'static str],
    action: SlashAction,
) -> SlashItem {
    SlashItem {
        title,
        tile: tile.into(),
        shortcut: None,
        action,
        keywords,
        name: "",
    }
}

impl SlashItem {
    fn typed(mut self, shortcut: &'static str) -> Self {
        self.shortcut = Some(shortcut);
        self
    }

    fn named(mut self, name: &'static str) -> Self {
        self.name = name;
        self
    }

    fn matches(&self, query: &str, group: Option<&SharedString>) -> bool {
        let title = self.title.to_lowercase();
        let group = group.map(|group| group.to_lowercase()).unwrap_or_default();
        query.to_lowercase().split_whitespace().all(|term| {
            title.contains(term)
                || group.contains(term)
                || self.name.contains(term)
                || self.keywords.iter().any(|keyword| keyword.contains(term))
        })
    }
}

impl SlashEntry {
    fn single(item: SlashItem, section: bool) -> Self {
        Self::Item { item, section }
    }

    fn group(
        title: SharedString,
        icon: IconName,
        section: bool,
        items: impl IntoIterator<Item = SlashItem>,
    ) -> Self {
        Self::Group {
            title,
            tile: icon.into(),
            items: items.into_iter().collect(),
            section,
        }
    }

    pub fn starts_section(&self) -> bool {
        matches!(
            self,
            Self::Item { section: true, .. } | Self::Group { section: true, .. }
        )
    }
}

fn menu(theme: &Theme, in_task: bool, templates: bool) -> Vec<SlashEntry> {
    let mut entries = Vec::new();
    if in_task {
        let fields = [TaskField::Due, TaskField::Priority, TaskField::Status];
        entries.extend(fields.map(|field| SlashEntry::single(task_field(field, ""), false)));
    }
    let mut first = headings();
    if let SlashEntry::Group { section, .. } = &mut first {
        *section = in_task;
    }
    entries.extend([
        first,
        lists(),
        SlashEntry::single(
            item(
                t!("editor:slash.table.title"),
                IconName::TableIcon,
                &["table", "columns", "rows", "grid"],
                SlashAction::Run(Command::Table),
            ),
            true,
        ),
        SlashEntry::single(
            item(
                t!("editor:slash.insertImage.title"),
                IconName::Image01Icon,
                &["image", "picture", "photo", "attachment", "upload"],
                SlashAction::Run(Command::InsertImage),
            ),
            false,
        ),
        blocks(),
        callouts(theme),
        math(),
        embeds(),
        text_colors(theme),
        highlights(theme),
    ]);
    if templates {
        let template = item(
            t!("editor:slash.insertTemplate.title"),
            IconName::NotepadTextDashedIcon,
            &["template", "snippet", "date", "time", "title", "title_slug"],
            SlashAction::Template,
        );
        entries.push(SlashEntry::single(template, true));
    }
    entries
}

pub fn slash_entries(
    query: &str,
    in_task: bool,
    templates: bool,
    theme: &Theme,
) -> Vec<SlashEntry> {
    if in_task && let Some(item) = field_with_value(query) {
        return vec![SlashEntry::single(item, false)];
    }
    let entries = menu(theme, in_task, templates);
    if query.trim().is_empty() {
        return entries;
    }
    let found = entries.into_iter().flat_map(|entry| match entry {
        SlashEntry::Item { item, .. } | SlashEntry::Found { item, .. } => vec![(item, None)],
        SlashEntry::Group { title, items, .. } => items
            .into_iter()
            .map(|item| (item, Some(title.clone())))
            .collect(),
    });
    found
        .filter(|(item, group)| item.matches(query, group.as_ref()))
        .map(|(item, group)| SlashEntry::Found { item, group })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{Appearance, AppearanceSettings};

    fn theme() -> Theme {
        Theme::resolve(AppearanceSettings::default(), Appearance::Light, 1440.)
    }

    fn found(query: &str, in_task: bool) -> Vec<String> {
        let entries = slash_entries(query, in_task, true, &theme());
        let names = entries.into_iter().map(|entry| match entry {
            SlashEntry::Item { item, .. } | SlashEntry::Found { item, .. } => item.title,
            SlashEntry::Group { title, .. } => title,
        });
        names.map(String::from).collect()
    }

    #[test]
    fn an_empty_query_browses_groups_and_typing_searches_all() {
        assert_eq!(found("", false)[..3], ["Headings", "Lists", "Table"]);
        assert_eq!(found("", true)[..2], ["Due date", "Priority"]);
        assert_eq!(found("bul", false), ["Bullet list"]);
        assert_eq!(found("callouts warn", false), ["Warning callout"]);
        assert!(found("zzz", false).is_empty());
    }

    #[test]
    fn a_task_field_takes_its_value_from_the_query() {
        let entries = slash_entries("due next friday", true, true, &theme());
        let [SlashEntry::Item { item, .. }] = entries.as_slice() else {
            panic!("one entry was expected");
        };
        let query = "next friday".to_owned();
        assert_eq!(
            item.action,
            SlashAction::Field {
                field: TaskField::Due,
                query
            }
        );
    }
}

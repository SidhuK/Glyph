use gpui::{Hsla, SharedString};

use crate::{
    assets::IconName,
    commands::Command,
    editor::{Paint, ribbon::highlight_label},
    t,
    theme::{HighlightColor, TextColor, Theme, color::fade},
    ui::{Glyph, Icon},
};

const TONE_FILL: f32 = 14.;
const HTML_STARTER: &str = "<div id=\"app\"></div>\n<style>\n  #app { padding: 16px; }\n</style>\n<script>\n  document.querySelector(\"#app\").textContent = \"Live HTML block\";\n</script>";
const SVG_STARTER: &str = "<svg viewBox=\"0 0 200 80\" xmlns=\"http://www.w3.org/2000/svg\">\n  <rect width=\"200\" height=\"80\" rx=\"12\" fill=\"tomato\" />\n  <text x=\"100\" y=\"48\" text-anchor=\"middle\">Glyph</text>\n</svg>";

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

fn headings() -> SlashEntry {
    let items = [
        item(
            t!("editor:slash.heading1.title"),
            IconName::Heading1,
            &["h1", "header", "title"],
            SlashAction::Run(Command::Heading1),
        )
        .typed("#"),
        item(
            t!("editor:slash.heading2.title"),
            IconName::Heading2,
            &["h2", "header"],
            SlashAction::Run(Command::Heading2),
        )
        .typed("##"),
        item(
            t!("editor:slash.heading3.title"),
            IconName::Heading3,
            &["h3", "header"],
            SlashAction::Run(Command::Heading3),
        )
        .typed("###"),
    ];
    SlashEntry::group(
        t!("editor:slash.groups.headings"),
        IconName::HeadingIcon,
        false,
        items,
    )
}

fn lists() -> SlashEntry {
    let items = [
        item(
            t!("editor:slash.bulletList.title"),
            IconName::LeftToRightListBulletIcon,
            &["ul", "bullet", "list"],
            SlashAction::Run(Command::BulletList),
        )
        .typed("-"),
        item(
            t!("editor:slash.numberedList.title"),
            IconName::LeftToRightListNumberIcon,
            &["ol", "ordered", "list"],
            SlashAction::Run(Command::NumberedList),
        )
        .typed("1."),
        item(
            t!("editor:slash.todoList.title"),
            IconName::ListChecks,
            &["todo", "task", "checklist", "list"],
            SlashAction::Run(Command::TodoList),
        )
        .typed("- [ ]"),
    ];
    SlashEntry::group(
        t!("editor:slash.groups.lists"),
        IconName::LeftToRightListBulletIcon,
        false,
        items,
    )
}

fn blocks() -> SlashEntry {
    let items = [
        item(
            t!("editor:slash.quote.title"),
            IconName::LeftToRightBlockQuoteIcon,
            &["blockquote", "quote"],
            SlashAction::Run(Command::Quote),
        )
        .typed(">"),
        item(
            t!("editor:slash.codeBlock.title"),
            IconName::SourceCodeIcon,
            &["code", "block"],
            SlashAction::Run(Command::CodeBlock),
        )
        .typed("```"),
        item(
            t!("editor:slash.divider.title"),
            IconName::SeparatorHorizontalIcon,
            &["hr", "divider", "rule"],
            SlashAction::Run(Command::Divider),
        )
        .typed("---"),
        item(
            t!("editor:slash.detailsBlock.title"),
            IconName::ListChevronsDownUpIcon,
            &["details", "toggle", "collapse", "accordion", "summary"],
            SlashAction::Run(Command::DetailsBlock),
        ),
        item(
            t!("editor:slash.tableOfContents.title"),
            IconName::LeftToRightListDashIcon,
            &["toc", "outline", "contents", "headings", "navigation"],
            SlashAction::Contents,
        ),
    ];
    SlashEntry::group(
        t!("editor:slash.groups.blocks"),
        IconName::BlocksIcon,
        true,
        items,
    )
}

fn callouts(theme: &Theme) -> SlashEntry {
    let colors = &theme.colors;
    let items = [
        item(
            t!("editor:slash.calloutInfo.title"),
            Tile::toned(IconName::InformationCircleIcon, colors.callout_info),
            &["callout", "info", "admonition"],
            SlashAction::Run(Command::CalloutInfo),
        ),
        item(
            t!("editor:slash.calloutTip.title"),
            Tile::toned(IconName::BulbIcon, colors.callout_tip),
            &["callout", "tip", "hint", "admonition"],
            SlashAction::Run(Command::CalloutTip),
        ),
        item(
            t!("editor:slash.calloutSuccess.title"),
            Tile::toned(IconName::CheckmarkCircle02Icon, colors.callout_tip),
            &["callout", "success", "done", "admonition"],
            SlashAction::Run(Command::CalloutSuccess),
        ),
        item(
            t!("editor:slash.calloutWarning.title"),
            Tile::toned(IconName::Alert02Icon, colors.callout_warning),
            &["callout", "warning", "warn", "admonition"],
            SlashAction::Run(Command::CalloutWarning),
        ),
        item(
            t!("editor:slash.calloutError.title"),
            Tile::toned(IconName::CancelCircleIcon, colors.callout_error),
            &["callout", "error", "danger", "admonition"],
            SlashAction::Run(Command::CalloutError),
        ),
    ];
    SlashEntry::group(
        t!("editor:slash.groups.callouts"),
        IconName::StickyNote01Icon,
        false,
        items,
    )
}

fn math() -> SlashEntry {
    let items = [
        item(
            t!("editor:slash.mathInline.title"),
            IconName::FunctionOfXIcon,
            &["latex", "math", "formula", "equation", "inline"],
            SlashAction::Math { display: false },
        ),
        item(
            t!("editor:slash.mathDisplay.title"),
            IconName::SummationIcon,
            &["latex", "math", "formula", "equation", "block", "display"],
            SlashAction::Math { display: true },
        ),
    ];
    SlashEntry::group(
        t!("editor:slash.groups.math"),
        IconName::MathIcon,
        false,
        items,
    )
}

fn embeds() -> SlashEntry {
    let items = [
        item(
            t!("editor:slash.mermaidChart.title"),
            IconName::FlowchartIcon,
            &["mermaid", "diagram", "flowchart", "graph"],
            SlashAction::Run(Command::MermaidChart),
        ),
        item(
            t!("editor:slash.htmlEmbed.title"),
            IconName::HtmlFiveIcon,
            &["html", "embed", "widget", "preview"],
            SlashAction::Embed {
                language: "html",
                text: HTML_STARTER,
            },
        ),
        item(
            t!("editor:slash.svgEmbed.title"),
            IconName::PenToolIcon,
            &["svg", "vector", "graphic", "embed", "preview"],
            SlashAction::Embed {
                language: "svg",
                text: SVG_STARTER,
            },
        ),
    ];
    SlashEntry::group(
        t!("editor:slash.groups.embeds"),
        IconName::CodeSquareIcon,
        false,
        items,
    )
}

fn text_colors(theme: &Theme) -> SlashEntry {
    let mut items: Vec<SlashItem> = TextColor::ALL
        .map(|color| {
            item(
                color.label(),
                Tile::letter(Some(color.resolve(theme)), None),
                &["color", "text"],
                SlashAction::Paint(Paint::Text(Some(color.id()))),
            )
            .named(color.id())
        })
        .into();
    items.push(item(
        t!("editor:slash.colorClear.title"),
        IconName::TextClearIcon,
        &["color", "text", "clear", "reset"],
        SlashAction::Paint(Paint::Text(None)),
    ));
    SlashEntry::group(
        t!("editor:slash.groups.textColor"),
        IconName::TextColorIcon,
        true,
        items,
    )
}

fn highlights(theme: &Theme) -> SlashEntry {
    let mut items: Vec<SlashItem> = HighlightColor::ALL
        .map(|color| {
            item(
                highlight_label(color),
                Tile::letter(None, Some(color.resolve(theme))),
                &["highlight", "text"],
                SlashAction::Paint(Paint::Highlight(Some(color.id()))),
            )
            .named(color.id())
        })
        .into();
    items.push(item(
        t!("editor:slash.highlightClear.title"),
        IconName::EraserIcon,
        &["highlight", "text", "clear", "reset"],
        SlashAction::Paint(Paint::Highlight(None)),
    ));
    SlashEntry::group(
        t!("editor:slash.groups.highlight"),
        IconName::HighlighterIcon,
        false,
        items,
    )
}

fn task_field(field: TaskField, query: &str) -> SlashItem {
    let action = SlashAction::Field {
        field,
        query: query.to_owned(),
    };
    match field {
        TaskField::Due => item(
            t!("editor:slash.taskDue.title"),
            IconName::Calendar03Icon,
            &["due", "date", "deadline", "task"],
            action,
        ),
        TaskField::Priority => item(
            t!("editor:slash.taskPriority.title"),
            IconName::Flag02Icon,
            &["priority", "urgent", "task"],
            action,
        ),
        TaskField::Status => item(
            t!("editor:slash.taskStatus.title"),
            IconName::DashedLineCircleIcon,
            &["status", "progress", "cancel", "task"],
            action,
        ),
    }
}

fn field_with_value(query: &str) -> Option<SlashItem> {
    let (word, value) = query.trim_start().split_once(' ')?;
    let field = match word.to_lowercase().as_str() {
        "due" => TaskField::Due,
        "priority" => TaskField::Priority,
        "status" => TaskField::Status,
        _ => return None,
    };
    Some(task_field(field, value.trim()))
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

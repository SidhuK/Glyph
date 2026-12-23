use super::{SlashAction, SlashEntry, SlashItem, TaskField, Tile, item};
use crate::{
    assets::IconName,
    commands::Command,
    editor::{Paint, ribbon::highlight_label},
    t,
    theme::{HighlightColor, TextColor, Theme},
};

const HTML_STARTER: &str = "<div id=\"app\"></div>\n<style>\n  #app { padding: 16px; }\n</style>\n<script>\n  document.querySelector(\"#app\").textContent = \"Live HTML block\";\n</script>";
const SVG_STARTER: &str = "<svg viewBox=\"0 0 200 80\" xmlns=\"http://www.w3.org/2000/svg\">\n  <rect width=\"200\" height=\"80\" rx=\"12\" fill=\"tomato\" />\n  <text x=\"100\" y=\"48\" text-anchor=\"middle\">Glyph</text>\n</svg>";

pub(super) fn headings() -> SlashEntry {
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

pub(super) fn lists() -> SlashEntry {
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

pub(super) fn blocks() -> SlashEntry {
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

pub(super) fn callouts(theme: &Theme) -> SlashEntry {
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

pub(super) fn math() -> SlashEntry {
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

pub(super) fn embeds() -> SlashEntry {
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

pub(super) fn text_colors(theme: &Theme) -> SlashEntry {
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

pub(super) fn highlights(theme: &Theme) -> SlashEntry {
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

pub(super) fn task_field(field: TaskField, query: &str) -> SlashItem {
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

pub(super) fn field_with_value(query: &str) -> Option<SlashItem> {
    let (word, value) = query.trim_start().split_once(' ')?;
    let field = match word.to_lowercase().as_str() {
        "due" => TaskField::Due,
        "priority" => TaskField::Priority,
        "status" => TaskField::Status,
        _ => return None,
    };
    Some(task_field(field, value.trim()))
}

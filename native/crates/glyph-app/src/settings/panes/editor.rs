use glyph_core::settings::EditorViewMode;
use gpui::{AnyElement, App, IntoElement, SharedString, Window};
use serde_json::json;

use super::heading_palette::heading_palette_picker;
use crate::{
    assets::IconName,
    settings::{
        pane::Pane,
        parts::{Section, SettingsRow},
    },
    t,
    theme::ActiveTheme as _,
    ui::Icon,
};

const COLORFUL: &str = "general-editor-colorful-headings";
const PALETTE: &str = "general-editor-heading-palette";

fn mode_icon(mode: &str) -> Option<IconName> {
    let mode: EditorViewMode = serde_json::from_value(json!(mode)).ok()?;
    Some(match mode {
        EditorViewMode::Plain => IconName::CodeIcon,
        EditorViewMode::Rich => IconName::PencilEdit02Icon,
        EditorViewMode::Preview => IconName::EyeIcon,
    })
}

fn text(name: &str, part: &str) -> SharedString {
    t!(&format!("settings.general:{name}.{part}"))
}

fn toggle(pane: &Pane, id: &'static str, name: &str, cx: &App) -> SettingsRow {
    pane.toggle(id, text(name, "label"), cx)
        .help(text(name, "description"))
}

fn colorful_headings(pane: &Pane, cx: &App) -> SettingsRow {
    let name = "editor.colorfulHeadings";
    let is_on = pane.is_on(COLORFUL, cx);
    let changed = pane.clone();
    let row = pane
        .row_for(&[COLORFUL, PALETTE], text(name, "label"), cx)
        .help(text(name, "description"))
        .toggle(is_on, move |checked, _, cx| {
            changed.write(COLORFUL, json!(checked), cx);
        });
    if is_on {
        row.control(heading_palette_picker(PALETTE, pane, cx))
    } else {
        row
    }
}

pub(super) fn content(pane: &Pane, _: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let size = cx.theme().scale.icon.sm;
    let modes = pane.select_with_icons(
        "general-editor-default-mode",
        |mode| Some(Icon::new(mode_icon(mode)?).size(size).into()),
        cx,
    );
    let editing = Section::new(t!("settings.general:editor.sectionTitle"))
        .rows([
            toggle(
                pane,
                "general-editor-table-of-contents",
                "editor.tableOfContents",
                cx,
            ),
            toggle(
                pane,
                "general-editor-frontmatter",
                "editor.showFrontmatter",
                cx,
            ),
            toggle(
                pane,
                "general-editor-heading-prefixes",
                "editor.headingPrefixes",
                cx,
            ),
            colorful_headings(pane, cx),
            toggle(
                pane,
                "general-editor-collapsible-headings",
                "editor.collapsibleHeadings",
                cx,
            ),
            toggle(
                pane,
                "general-editor-collapsible-lists",
                "editor.collapsibleLists",
                cx,
            ),
            toggle(pane, "general-editor-spell-check", "editor.spellCheck", cx),
        ])
        .row(
            pane.row(
                "general-editor-default-mode",
                t!("settings.general:editor.defaultEditorMode.label"),
                cx,
            )
            .help(t!("settings.general:editor.defaultEditorMode.description"))
            .control(modes),
        );
    let presentation = Section::new(t!("settings.general:editorPresentation.sectionTitle"))
        .row(toggle(
            pane,
            "appearance-editor-presentation-beautiful-tags",
            "editorPresentation.beautifulTags",
            cx,
        ))
        .row(
            pane.choice(
                "appearance-editor-presentation-width",
                t!("settings.general:editorPresentation.editorWidth.label"),
                cx,
            )
            .help(t!(
                "settings.general:editorPresentation.editorWidth.description"
            )),
        );
    vec![editing.into_any_element(), presentation.into_any_element()]
}

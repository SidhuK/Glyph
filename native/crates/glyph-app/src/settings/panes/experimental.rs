use glyph_core::settings::{FocusMode, editor_settings::EDITOR_RAW_MARKDOWN_LIVE_PREVIEW};
use gpui::{AnyElement, App, IntoElement, Window};
use serde_json::json;

use crate::{
    assets::IconName,
    settings::{
        pane::Pane,
        parts::{Section, info_hint},
    },
    t,
    theme::ActiveTheme as _,
    ui::Icon,
};

fn focus_icon(mode: &str) -> Option<IconName> {
    let mode: FocusMode = serde_json::from_value(json!(mode)).ok()?;
    Some(match mode {
        FocusMode::Off => IconName::UnavailableIcon,
        FocusMode::Paragraph => IconName::ParagraphIcon,
        FocusMode::Sentence => IconName::TextIcon,
    })
}

pub(super) fn content(pane: &Pane, _: &mut Window, cx: &mut App) -> Vec<AnyElement> {
    let size = cx.theme().scale.icon.sm;
    let focus_modes = pane.select_with_icons(
        "general-editor-focus-mode",
        |mode| Some(Icon::new(focus_icon(mode)?).size(size).into()),
        cx,
    );
    let is_live = pane.settings(cx).editor.raw_markdown_live_preview;
    let features = Section::new(t!("settings.general:experimental.sectionTitle"))
        .description(t!("settings.general:experimental.sectionDescription"))
        .row(
            pane.toggle(
                "appearance-layout-note-side-peek",
                t!("settings.general:experimental.noteSidePeek.label"),
                cx,
            )
            .help(t!("settings.general:experimental.noteSidePeek.description")),
        )
        .row(
            pane.toggle(
                "general-editor-vim-mode",
                t!("settings.general:editor.vimMode.label"),
                cx,
            )
            .beside_label(info_hint(
                "vim-mode-info",
                t!("settings.general:editor.vimMode.helpAriaLabel"),
                t!("settings.general:editor.vimMode.info"),
            ))
            .help(t!("settings.general:editor.vimMode.description")),
        )
        .row(
            pane.app_toggle(
                "general-editor-raw-live-preview",
                t!("settings.general:editor.rawLivePreview.label"),
                is_live,
                &EDITOR_RAW_MARKDOWN_LIVE_PREVIEW,
                cx,
            )
            .help(t!("settings.general:editor.rawLivePreview.description")),
        )
        .row(
            pane.toggle(
                "general-editor-zen-mode",
                t!("settings.general:experimental.zenMode.label"),
                cx,
            )
            .help(t!("settings.general:experimental.zenMode.description")),
        )
        .row(
            pane.toggle(
                "general-editor-format-bar",
                t!("settings.general:editor.formatBar.label"),
                cx,
            )
            .help(t!("settings.general:editor.formatBar.description")),
        )
        .row(
            pane.row(
                "general-editor-focus-mode",
                t!("settings.general:editor.focusMode.label"),
                cx,
            )
            .help(t!("settings.general:editor.focusMode.description"))
            .control(focus_modes),
        );
    vec![features.into_any_element()]
}

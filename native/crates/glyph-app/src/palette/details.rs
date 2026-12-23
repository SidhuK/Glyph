use gpui::{AnyElement, Context, FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

use super::{catalog::shortcut_keys, footer::keycap, preview::PreviewBody, state::Palette};
use crate::{
    commands::Command,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Named as _},
};

impl Palette {
    pub(super) fn note_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let Some((preview, body)) = self
            .preview
            .as_ref()
            .and_then(|preview| Some((preview, preview.body.as_ref()?)))
        else {
            return div().into_any_element();
        };
        let note = |text: SharedString| {
            div()
                .text_size(theme.scale.text.sm)
                .text_color(theme.colors.text_tertiary)
                .child(text)
                .into_any_element()
        };
        let body = match body {
            PreviewBody::Failed(error) => note(error.clone()),
            PreviewBody::Empty => note(t!("editor:embed.empty")),
            PreviewBody::Note {
                view: Some(view), ..
            } => view.clone().into_any_element(),
            PreviewBody::Note { note, view: None } => div()
                .text_size(theme.scale.text.sm)
                .line_height(gpui::relative(1.45))
                .text_color(theme.colors.text_secondary)
                .child(note.text.clone())
                .into_any_element(),
        };
        div()
            .id("palette-preview")
            .size_full()
            .overflow_y_scroll()
            .p(px(10.))
            .children(preview.meta.clone().map(|meta| {
                div()
                    .mb(px(8.))
                    .truncate()
                    .text_size(theme.scale.text.xs)
                    .text_color(theme.colors.text_tertiary)
                    .child(meta)
            }))
            .child(body)
            .into_any_element()
    }

    pub(super) fn command_pane(&self, cx: &mut Context<Self>) -> AnyElement {
        let Some(entry) = self.selected_result().and_then(|result| self.entry(result)) else {
            return div().into_any_element();
        };
        let command = entry.runs();
        let kind = t!("commandPalette.commandKind");
        let kicker = if entry.item.category_label.is_empty() {
            kind.to_string()
        } else {
            format!("{} · {kind}", entry.item.category_label)
        };
        let title = entry.item.label.clone();
        let keys = command.and_then(|command| shortcut_keys(command, cx));
        let is_configurable = command.is_some_and(Command::is_shortcut_configurable);
        let edit = is_configurable.then(|| {
            let theme = cx.theme();
            div()
                .id("edit-shortcut")
                .named(Role::Button, t!("commandPalette.editShortcut"))
                .tab_index(0)
                .inner_focus_ring(cx)
                .self_start()
                .mt(px(4.))
                .text_size(theme.scale.text.xs)
                .text_color(theme.colors.accent_color)
                .hover(|link| link.underline())
                .child(t!("commandPalette.editShortcut"))
                .on_click(cx.listener(|palette, _, window, cx| {
                    palette.run_command(Command::OpenShortcutsSettings, window, cx);
                }))
        });
        let theme = cx.theme();
        let colors = &theme.colors;
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .py(px(16.))
            .px(px(18.))
            .child(
                div()
                    .text_size(theme.scale.text.xs)
                    .text_color(colors.text_tertiary)
                    .child(kicker),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .children(command.map(|command| {
                div()
                    .text_size(theme.scale.text.sm)
                    .line_height(gpui::relative(1.45))
                    .text_color(colors.text_secondary)
                    .child(command.description())
            }))
            .children(keys.map(|keys| {
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(12.))
                    .mt(px(8.))
                    .pt(px(10.))
                    .border_t_1()
                    .border_color(colors.border_light)
                    .text_size(theme.scale.text.sm)
                    .text_color(colors.text_secondary)
                    .child(t!("commandPalette.shortcut"))
                    .child(keycap(keys, cx))
            }))
            .children(edit)
            .into_any_element()
    }
}

use glyph_core::{
    settings::{SettingsSearchEntry, editable::SettingControl},
    templates::TemplateEntry,
};
use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, Role, SharedString, Window, div, prelude::*,
    px, transparent_black,
};
use serde_json::Value;

use super::{
    footer::editor_footer,
    setting_editor::SettingEditor,
    state::{Palette, Step},
    view::line_height,
};
use crate::{
    i18n::AppText,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{
        Button, ButtonSize, ButtonVariant, FocusRing as _, HoverFill, HoverFilled as _, Named as _,
        TextField,
    },
};

const INDENT: f32 = 38.;
const RING: f32 = 2.;
const MARKDOWN: &str = ".md";

impl Palette {
    fn breadcrumb(&self, label: SharedString, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let ink = theme.colors.text_primary;
        div()
            .id("palette-back")
            .named(Role::Button, label.clone())
            .tab_index(0)
            .inner_focus_ring(cx)
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .gap(px(8.))
            .min_h(px(32.))
            .px(px(12.))
            .font_weight(FontWeight::MEDIUM)
            .text_color(theme.colors.text_secondary)
            .hover(move |row| row.text_color(ink))
            .child(
                div()
                    .w(px(18.))
                    .text_center()
                    .text_size(px(16.))
                    .text_color(theme.colors.text_tertiary)
                    .child("←"),
            )
            .child(label)
            .on_click(cx.listener(|palette, _, window, cx| palette.leave_step(window, cx)))
            .into_any_element()
    }

    fn options(&self, editor: &SettingEditor, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let options = editor.options(&self.sources.settings, &self.sources.folders, cx);
        let is_busy = self.sources.pending.is_some();
        let theme = cx.theme();
        let hover = theme.colors.bg_hover;
        let ring = fade(theme.colors.text_primary, 18.);
        let options = options.into_iter().enumerate().map(|(index, option)| {
            let is_highlighted = index == editor.highlighted;
            div()
                .id(("palette-option", index))
                .named(Role::ListBoxOption, option.label.clone())
                .aria_selected(option.is_selected)
                .when(is_highlighted, |row| row.aria_active_descendant())
                .flex()
                .flex_none()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .min_h(px(32.))
                .pl(px(INDENT - RING))
                .pr(px(8. - RING))
                .border(px(RING))
                .border_color(transparent_black())
                .rounded(theme.radius.md)
                .font_weight(FontWeight::MEDIUM)
                .when(is_highlighted, |row| row.bg(hover).border_color(ring))
                .when(!is_highlighted, |row| {
                    row.hover_fill(HoverFill::new(hover, theme.radius.md))
                })
                .when(is_busy, |row| row.opacity(0.52))
                .child(div().min_w_0().truncate().child(option.label))
                .children(option.is_selected.then_some("✓"))
                .on_click(cx.listener(move |palette, _, _, cx| palette.apply_option(index, cx)))
                .into_any_element()
        });
        options.collect()
    }

    fn control(&self, editor: &SettingEditor, title: String, cx: &mut Context<Self>) -> AnyElement {
        let is_busy = self.sources.pending.is_some();
        match editor.setting.control {
            SettingControl::Choice(_) | SettingControl::Path => {
                let options = self.options(editor, cx);
                let search = editor.input.as_ref().map(|input| {
                    div()
                        .flex_none()
                        .mt(px(4.))
                        .mx(px(3.))
                        .mb(px(8.))
                        .child(TextField::new(input))
                });
                div()
                    .flex()
                    .flex_col()
                    .pt(px(2.))
                    .children(search)
                    .children(options)
                    .into_any_element()
            }
            SettingControl::Number { .. } | SettingControl::Text => {
                let label = if is_busy {
                    t!("commandPalette.saving")
                } else {
                    t!("commandPalette.save")
                };
                let save = Button::new("save-setting", label)
                    .variant(ButtonVariant::Primary)
                    .size(ButtonSize::Small)
                    .disabled(is_busy || editor.typed_value(cx).is_none())
                    .on_click(cx.listener(|palette, _, _, cx| palette.apply_typed(cx)));
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .pt(px(8.))
                    .px(px(3.))
                    .pb(px(2.))
                    .children(editor.input.as_ref().map(TextField::new))
                    .child(save)
                    .into_any_element()
            }
            SettingControl::Action => {
                let label = if is_busy {
                    t!("commandPalette.running")
                } else {
                    t!("commandPalette.runAction")
                };
                let id = editor.setting.id;
                let run = Button::new("run-setting", label)
                    .variant(ButtonVariant::Primary)
                    .size(ButtonSize::Small)
                    .disabled(is_busy)
                    .on_click(cx.listener(move |palette, _, _, cx| {
                        palette.write_setting(id, Value::Bool(true), cx);
                    }));
                status(title, None, run, cx)
            }
            SettingControl::Toggle => div().into_any_element(),
        }
    }

    pub(super) fn setting_step(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let Some(Step::Setting(editor)) = &self.step else {
            return Vec::new();
        };
        let entry =
            SettingsSearchEntry::for_setting(editor.setting.id, editor.setting.tab(), &AppText);
        let label = t!(
            "commandPalette.settingsBreadcrumb",
            pane = entry.tab_label,
            title = entry.title
        );
        let back = self.breadcrumb(label, cx);
        let control = self.control(editor, entry.title, cx);
        let theme = cx.theme();
        let tallest = px(620.).min(window.viewport_size().height * 0.85 - px(32.));
        let content = div()
            .id("palette-setting")
            .track_focus(&editor.focus)
            .flex()
            .flex_col()
            .max_h(tallest - px(super::view::FOOTER_HEIGHT))
            .overflow_y_scroll()
            .pt(px(6.))
            .px(px(6.))
            .pb(px(8.))
            .line_height(line_height(theme))
            .child(back)
            .children(entry.description.map(|description| {
                div()
                    .mt(px(2.))
                    .mr(px(12.))
                    .mb(px(8.))
                    .ml(px(INDENT))
                    .text_size(theme.scale.text.xs)
                    .line_height(gpui::relative(1.45))
                    .text_color(theme.colors.text_tertiary)
                    .child(description)
            }))
            .children(self.sources.setting_error.clone().map(|error| {
                div()
                    .mt(px(4.))
                    .mx(px(13.))
                    .mb(px(8.))
                    .text_size(theme.scale.text.sm)
                    .text_color(theme.colors.status_danger_fg)
                    .child(error)
            }))
            .child(control)
            .into_any_element();
        let footer = editor_footer(editor.picks_from_list(), cx).into_any_element();
        vec![content, footer]
    }

    pub(super) fn template_step(
        &self,
        template: &TemplateEntry,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let back = self.breadcrumb(t!("commandPalette.templateBreadcrumb"), cx);
        let name = &template.name;
        let stem = name.len().checked_sub(MARKDOWN.len()).filter(|split| {
            let ending = name.get(*split..);
            ending.is_some_and(|ending| ending.eq_ignore_ascii_case(MARKDOWN))
        });
        let title = stem
            .map_or(name.as_str(), |split| &name[..split])
            .to_owned();
        let create = Button::new("use-template", t!("commandPalette.createFromTemplate"))
            .variant(ButtonVariant::Primary)
            .size(ButtonSize::Small)
            .on_click(cx.listener(|palette, _, window, cx| palette.use_template(window, cx)));
        let status = status(title, Some(template.rel_path.clone()), create, cx);
        div()
            .pt(px(6.))
            .px(px(6.))
            .pb(px(8.))
            .child(back)
            .child(status)
            .into_any_element()
    }
}

fn status(title: String, detail: Option<String>, button: Button, cx: &App) -> AnyElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .items_start()
        .gap(px(8.))
        .mt(px(4.))
        .mr(px(3.))
        .mb(px(2.))
        .ml(px(INDENT))
        .py(px(8.))
        .text_size(theme.scale.text.sm)
        .text_color(theme.colors.text_secondary)
        .child(div().font_weight(FontWeight::BOLD).child(title))
        .children(detail)
        .child(button)
        .into_any_element()
}

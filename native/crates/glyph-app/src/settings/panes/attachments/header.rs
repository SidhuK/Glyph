use glyph_core::attachment_filters::{
    AttachmentSort, AttachmentTotals, AttachmentUsage, format_bytes,
};
use gpui::{Context, FontWeight, IntoElement, Window, div, prelude::*, px};

use super::{
    AttachmentsPane,
    row::{ACTIONS_COLUMN, CHECK, OVERHANG, SIZE_COLUMN},
    text,
};
use crate::{
    assets::IconName,
    i18n::app_language,
    settings::{
        pane::settings_select,
        parts::{SettingsButton, Tone, text_box},
    },
    t,
    theme::ActiveTheme as _,
    ui::{Checkbox, FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _, SelectOption},
};

impl AttachmentsPane {
    fn usage_tab(
        &self,
        usage: AttachmentUsage,
        name: &'static str,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let is_active = self.filters.usage == usage;
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id(name)
            .named_choice(text(&format!("usage.{name}")), is_active)
            .flex()
            .h(px(26.))
            .px(px(8.))
            .items_center()
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_secondary)
            .map(|tab| {
                if is_active {
                    return tab.bg(colors.bg_active).text_color(colors.text_primary);
                }
                tab.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                    .hover(move |style| style.text_color(colors.text_primary))
            })
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(text(&format!("usage.{name}")))
            .on_click(cx.listener(move |attachments, _, _, cx| {
                attachments.filters.usage = usage;
                cx.notify();
            }))
    }

    pub(super) fn toolbar(&self, window: &Window, cx: &Context<Self>) -> impl IntoElement + use<> {
        let attachments = cx.entity();
        let sorts = [
            (AttachmentSort::Size, "size"),
            (AttachmentSort::Name, "name"),
        ];
        let sorts =
            sorts.map(|(sort, name)| SelectOption::new(sort, text(&format!("sort.{name}"))));
        let sort = settings_select(
            "attachment-sort",
            self.filters.sort,
            sorts.into(),
            cx,
            move |sort, _, cx| {
                attachments.update(cx, |attachments, cx| {
                    attachments.filters.sort = sort;
                    cx.notify();
                });
            },
        )
        .min_w_0();
        let icon = Icon::new(IconName::Search01Icon)
            .size(cx.theme().scale.icon.sm)
            .color(cx.theme().colors.text_tertiary);
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .py(px(12.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(2.))
                    .child(self.usage_tab(AttachmentUsage::Unused, "unused", cx))
                    .child(self.usage_tab(AttachmentUsage::All, "all", cx)),
            )
            .child(
                text_box(&self.search, px(120.), false, window, cx)
                    .flex_1()
                    .pl(px(30.))
                    .relative()
                    .child(div().absolute().left(px(10.)).child(icon)),
            )
            .child(div().flex_none().child(sort))
    }

    fn selection_actions(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let (clearer, trasher) = (cx.entity(), cx.entity());
        let clear = SettingsButton::new("clear-selection", text("clearSelection"), move |_, cx| {
            clearer.update(cx, |attachments, cx| {
                attachments.filters.clear_selection();
                cx.notify();
            });
        });
        let trash =
            SettingsButton::new("trash-selection", text("moveToTrash"), move |window, cx| {
                trasher.update(cx, |attachments, cx| attachments.confirm_trash(window, cx));
            });
        div()
            .flex()
            .flex_none()
            .gap(px(6.))
            .child(clear.tone(Tone::Ghost))
            .child(
                trash
                    .tone(Tone::Destructive)
                    .disabled(self.trashing.is_some()),
            )
    }

    pub(super) fn list_header(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let entries = self.entries();
        let totals = AttachmentTotals::of(self.filters.selected(entries));
        let is_active = totals.count > 0;
        let is_all = self.filters.is_all_selected(entries);
        let visible = self.filters.visible(entries);
        let has_selectable = visible.iter().any(|entry| entry.is_unused());
        let title = if is_active {
            t!(
                "settings.general:attachments.selectedSummary",
                count = totals.count,
                size = format_bytes(totals.bytes, app_language())
            )
        } else {
            text("columns.name")
        };
        let attachments = cx.entity();
        let check = Checkbox::new("select-all", is_all, move |checked, _, cx| {
            attachments.update(cx, |attachments, cx| {
                let entries = attachments.entries.clone().unwrap_or_default();
                match checked {
                    true => attachments.filters.select_all(&entries),
                    false => attachments.filters.clear_selection(),
                }
                cx.notify();
            });
        })
        .size(px(CHECK))
        .disabled(!has_selectable);
        let check = match has_selectable {
            true => div().child(check.label(title)),
            false => div()
                .flex()
                .gap(px(8.))
                .items_center()
                .child(check)
                .child(title),
        };
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .flex()
            .h(px(36.))
            .mx(px(-OVERHANG))
            .px(px(OVERHANG))
            .items_center()
            .gap(px(10.))
            .border_t_1()
            .border_color(colors.border_light)
            .font_weight(FontWeight::MEDIUM)
            .map(|header| match is_active {
                true => header
                    .text_size(theme.scale.text.sm)
                    .text_color(colors.text_primary),
                false => header
                    .text_size(theme.scale.text.xs)
                    .text_color(colors.text_tertiary),
            })
            .child(div().flex().flex_1().min_w_0().child(check))
            .map(|header| {
                if is_active {
                    return header.child(self.selection_actions(cx));
                }
                header.child(
                    div()
                        .flex()
                        .flex_none()
                        .w(px(SIZE_COLUMN))
                        .mr(px(ACTIONS_COLUMN))
                        .justify_end()
                        .child(text("columns.size")),
                )
            })
    }
}

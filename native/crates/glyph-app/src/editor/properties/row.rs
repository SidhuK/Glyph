use gpui::{AnyElement, Context, FontWeight, KeyDownEvent, Window, div, prelude::*, px, relative};

use super::{
    edit::Part,
    kinds::{KINDS, kind_icon, kind_label, known_kind, property_icon},
    panel::{PropertiesPanel, labelled},
    trigger::Trigger,
};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{
        DropdownMenu, FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, IconButton,
        Menu, MenuItem, bare_input,
    },
};

pub const ROW: f32 = 28.;
const LABEL_TO_BASE: f32 = 104. / 14.;

impl PropertiesPanel {
    fn kind_badge(&self, id: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let property = &self.row(id)?.property;
        let kind = known_kind(&property.kind);
        let theme = cx.theme();
        let colors = theme.colors;
        let title = t!("editor:propertyKind.title", label = kind_label(kind));
        let face = div()
            .id(("property-kind", id))
            .flex()
            .flex_none()
            .items_center()
            .justify_center()
            .w(px(18.))
            .h(px(20.))
            .rounded(theme.radius.md - px(1.))
            .text_color(colors.text_tertiary)
            .tab_index(0)
            .inner_focus_ring(cx)
            .hover_fill(HoverFill::new(
                fade(colors.interactive_accent, 6.),
                theme.radius.md - px(1.),
            ))
            .child(Icon::new(property_icon(&property.key, kind)).size(theme.scale.icon.sm))
            .hinted(title);
        let panel = cx.entity().downgrade();
        let menu = DropdownMenu::new(("property-kinds", id), Trigger::new(face), move |_, _| {
            let items = KINDS.map(|choice| {
                let panel = panel.clone();
                MenuItem::new(kind_label(choice), move |window, cx| {
                    panel
                        .update(cx, |panel, cx| {
                            let set = |property: &mut glyph_core::api::NoteProperty| {
                                choice.clone_into(&mut property.kind);
                            };
                            panel.change(id, set, window, cx);
                        })
                        .ok();
                })
                .icon(kind_icon(choice))
                .checked(choice == kind)
            });
            Menu::new().items(items)
        });
        Some(menu.into_any_element())
    }

    fn key_cell(&self, id: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let theme = cx.theme();
        let colors = theme.colors;
        if let Some(editing) = self.editing(id, Part::Key) {
            let field = div()
                .flex()
                .items_center()
                .flex_1()
                .min_w_0()
                .h(px(22.))
                .text_color(colors.text_primary)
                .child(bare_input(&editing.state).text_size(theme.scale.text.xs));
            return Some(field.into_any_element());
        }
        let label = labelled(&self.row(id)?.property.key);
        let blank = label.is_empty();
        let cell = div()
            .id(("property-key", id))
            .flex()
            .flex_1()
            .min_w_0()
            .items_center()
            .h(px(ROW))
            .text_size(theme.scale.text.sm)
            .text_color(match blank {
                true => colors.text_tertiary,
                false => colors.text_secondary,
            })
            .cursor_text()
            .tab_index(0)
            .inner_focus_ring(cx)
            .hover(|style| style.text_color(colors.text_primary))
            .child(div().min_w_0().truncate().child(match blank {
                true => t!("editor:properties.unnamed"),
                false => label,
            }))
            .on_click(cx.listener(move |panel, _, window, cx| panel.edit_key(id, window, cx)));
        Some(cell.into_any_element())
    }

    pub(super) fn row_element(
        &mut self,
        id: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let value = self.value_cell(id, window, cx)?;
        let (kind, key) = (self.kind_badge(id, cx)?, self.key_cell(id, cx)?);
        let theme = cx.theme().clone();
        let group = gpui::SharedString::from(format!("property-{id}"));
        let row = div()
            .id(("property", id))
            .group(group.clone())
            .relative()
            .flex()
            .items_start()
            .gap(px(12.))
            .py((self.row_height - px(ROW)) / 2.)
            .pr(px(24.))
            .font_weight(FontWeight::NORMAL)
            .line_height(relative(1.35))
            .capture_key_down(cx.listener(|panel, event: &KeyDownEvent, window, cx| {
                panel.key(event, window, cx);
            }))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(8.))
                    .w(theme.scale.text.base * LABEL_TO_BASE)
                    .min_h(px(ROW))
                    .child(kind)
                    .child(key),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .flex_col()
                    .min_w_0()
                    .items_start()
                    .justify_center()
                    .min_h(px(ROW))
                    .text_size(theme.scale.text.sm)
                    .text_color(theme.colors.text_primary)
                    .child(value),
            )
            .child(
                div()
                    .absolute()
                    .right_0()
                    .top_0()
                    .bottom_0()
                    .flex()
                    .items_center()
                    .invisible()
                    .group_hover(group, |style| style.visible())
                    .child(
                        IconButton::new(("remove-property", id), IconName::Cancel01Icon)
                            .size(px(18.))
                            .icon_size(theme.scale.icon.xs)
                            .color(theme.colors.text_tertiary)
                            .on_click(cx.listener(move |panel, _, window, cx| {
                                panel.remove(id, window, cx);
                            })),
                    ),
            );
        Some(row.into_any_element())
    }
}

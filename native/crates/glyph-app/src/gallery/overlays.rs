use gpui::{Anchor, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};

use super::{row, section};
use crate::{
    assets::IconName,
    theme::TextColor,
    ui::{
        AppearancePicker, Button, ButtonVariant, ConfirmDialog, DropdownMenu, EmptyState,
        FloatingSurface, Menu, MenuItem, Split, Toast, popover, show_context_menu, virtual_rows,
    },
};

const ROWS: usize = 10_000;

pub(super) struct Overlays {
    picker: Entity<AppearancePicker>,
    ratio: f32,
    scroll: gpui::UniformListScrollHandle,
}

fn sample_menu() -> Menu {
    Menu::new()
        .label("Sort by")
        .item(
            MenuItem::new("Name", |_, _| {})
                .icon(IconName::File01Icon)
                .checked(true),
        )
        .item(
            MenuItem::new("Date modified", |_, _| {})
                .icon(IconName::Clock01Icon)
                .trailing("⌘D"),
        )
        .item(MenuItem::submenu(
            "More",
            Menu::new()
                .item(MenuItem::new("Created", |_, _| {}))
                .item(MenuItem::new("Size", |_, _| {})),
        ))
        .separator()
        .item(MenuItem::new("Unavailable", |_, _| {}).disabled(true))
        .item(
            MenuItem::new("Delete", |_, _| {})
                .icon(IconName::Delete02Icon)
                .destructive(),
        )
}

fn outline(id: &'static str, label: &'static str) -> Button {
    Button::new(id, label).variant(ButtonVariant::Outline)
}

impl Overlays {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            picker: cx.new(|cx| {
                AppearancePicker::new(Some("alien".into()), window, cx)
                    .with_emoji()
                    .with_colors(Some(TextColor::Purple))
            }),
            ratio: 0.5,
            scroll: gpui::UniformListScrollHandle::new(),
        }
    }

    fn menus() -> impl IntoElement {
        row()
            .child(DropdownMenu::new(
                "menu",
                outline("menu-trigger", "Menu"),
                |_, _| sample_menu(),
            ))
            .child(
                popover("popover")
                    .anchor(Anchor::TopLeft)
                    .trigger(outline("popover-trigger", "Popover"))
                    .content(|_, _, _| {
                        FloatingSurface::new()
                            .w(px(240.))
                            .p(px(16.))
                            .child("Popover content")
                    }),
            )
            .child(
                div()
                    .id("context-area")
                    .p(px(8.))
                    .child("Right-click")
                    .on_mouse_down(gpui::MouseButton::Right, |event, window, cx| {
                        show_context_menu(sample_menu(), event.position, window, cx)
                    }),
            )
    }

    fn messages() -> impl IntoElement {
        row()
            .child(outline("dialog", "Dialog").on_click(|_, window, cx| {
                let dialog = ConfirmDialog {
                    title: "Delete note?".into(),
                    description: "The note moves to the Trash.".into(),
                    confirm: "Delete".into(),
                    destructive: true,
                };
                dialog.open(window, cx, |window, cx| {
                    Toast::success("Deleted").show(window, cx)
                });
            }))
            .child(
                outline("toast", "Toast")
                    .on_click(|_, window, cx| Toast::success("Note created").show(window, cx)),
            )
            .child(
                outline("toast-error", "Error toast").on_click(|_, window, cx| {
                    Toast::error("Could not save the note")
                        .description("The folder is read-only.")
                        .action("Try again", |_, _| {})
                        .show(window, cx)
                }),
            )
    }
}

impl Render for Overlays {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let resize = move |ratio, _: &mut Window, cx: &mut gpui::App| {
            view.update(cx, |overlays, cx| {
                overlays.ratio = ratio;
                cx.notify();
            })
        };
        let rows = virtual_rows("rows", ROWS, &self.scroll, |range, _, _| {
            range
                .map(|index| div().px(px(8.)).child(format!("Row {index}")))
                .collect()
        });
        let empty = EmptyState::new("Nothing here")
            .icon(IconName::Folder01Icon)
            .description("Add a note to get started.");
        div()
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(section("Menus and popovers", Self::menus(), cx))
            .child(section("Dialogs and toasts", Self::messages(), cx))
            .child(section(
                "Resizable split, empty state and virtual rows",
                div()
                    .h(px(180.))
                    .child(Split::new("split", self.ratio, empty, rows, resize)),
                cx,
            ))
            .child(section(
                "Appearance picker",
                row().child(FloatingSurface::new().child(self.picker.clone())),
                cx,
            ))
    }
}

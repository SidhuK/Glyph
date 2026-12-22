mod calendar;
mod item;
mod order;

use glyph_core::{
    api::settings_write_sidebar_layout,
    settings::{
        SidebarItem, SidebarVisibility,
        app_settings::{SIDEBAR_ORDER, SIDEBAR_VISIBILITY},
        setting_write,
        sidebar::DEFAULT_SIDEBAR_ORDER,
    },
};
use gpui::{Context, DragMoveEvent, IntoElement, Render, SharedString, Window, prelude::*};

use self::{
    calendar::calendar_options,
    item::{DraggedItem, ItemRow},
    order::{moved, stored_order, visible_order},
};
use crate::{
    settings::{
        pane::Pane,
        parts::{Section, SettingsButton, Tone},
    },
    t,
};

fn text(key: &str) -> SharedString {
    t!(&format!("settings.sidebar:{key}"))
}

fn item_label(item: SidebarItem) -> SharedString {
    match item {
        SidebarItem::NewNote => text("items.newNoteAndCanvas.label"),
        item => text(&format!("items.{item}.label")),
    }
}

struct Drag {
    held: SidebarItem,
    order: Vec<SidebarItem>,
}

pub(super) struct SidebarPane {
    pane: Pane,
    drag: Option<Drag>,
}

impl SidebarPane {
    pub fn new(pane: Pane) -> Self {
        Self { pane, drag: None }
    }

    fn order(&self, cx: &gpui::App) -> Vec<SidebarItem> {
        let drag = self.drag.as_ref();
        drag.map_or_else(
            || visible_order(&self.pane.settings(cx).ui.sidebar_order),
            |drag| drag.order.clone(),
        )
    }

    fn drag_over(
        &mut self,
        item: SidebarItem,
        event: &DragMoveEvent<DraggedItem>,
        cx: &mut Context<Self>,
    ) {
        let pointer = event.event.position.y;
        if pointer < event.bounds.top() || pointer >= event.bounds.bottom() {
            return;
        }
        let held = event.drag(cx).item;
        let order = moved(&self.order(cx), held, item);
        self.drag = Some(Drag { held, order });
        cx.notify();
    }

    fn drop_item(&mut self, cx: &mut Context<Self>) {
        let Some(drag) = self.drag.take() else {
            return;
        };
        let order = stored_order(&drag.order);
        self.pane.save(cx, move |core, _| {
            setting_write(core, &SIDEBAR_ORDER, &order)
        });
        cx.notify();
    }

    fn show(&self, item: SidebarItem, is_visible: bool, cx: &mut gpui::App) {
        let mut visibility = self.pane.settings(cx).ui.sidebar_visibility.clone();
        visibility.set(item, is_visible);
        if item == SidebarItem::NewNote {
            visibility.set(SidebarItem::NewCanvas, is_visible);
        }
        self.pane.save(cx, move |core, _| {
            setting_write(core, &SIDEBAR_VISIBILITY, &visibility)
        });
    }

    fn row(&self, item: SidebarItem, cx: &Context<Self>) -> ItemRow {
        let visibility = &self.pane.settings(cx).ui.sidebar_visibility;
        let is_visible = visibility.is_visible(item)
            || item == SidebarItem::NewNote && visibility.is_visible(SidebarItem::NewCanvas);
        let sidebar = cx.entity();
        ItemRow::new(item, item_label(item), is_visible, move |checked, _, cx| {
            sidebar.update(cx, |sidebar, cx| sidebar.show(item, checked, cx));
        })
    }

    fn reset(&self, cx: &mut gpui::App) {
        self.pane.save(cx, |core, _| {
            let visibility = SidebarVisibility::default();
            settings_write_sidebar_layout(core, &visibility, &DEFAULT_SIDEBAR_ORDER)
        });
    }
}

impl Render for SidebarPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.drag.is_some() && !cx.has_active_drag() {
            self.drag = None;
        }
        let held = self.drag.as_ref().map(|drag| drag.held);
        let sidebar = cx.entity();
        let reset = SettingsButton::new("reset-sidebar", text("reset"), move |_, cx| {
            sidebar.update(cx, |sidebar, cx| sidebar.reset(cx));
        })
        .tone(Tone::Ghost)
        .hint(text("resetToDefaults"));
        let mut section = Section::new(text("sectionTitle"))
            .description(text("sectionDescription"))
            .aside(reset)
            .placed(self.pane.place(&["sidebar-layout"], cx));
        for item in self.order(cx) {
            let row = self.row(item, cx).draggable(held == Some(item));
            section = section.element(
                gpui::div()
                    .on_drag_move(cx.listener(move |sidebar, event, _, cx| {
                        sidebar.drag_over(item, event, cx);
                    }))
                    .on_drop(cx.listener(|sidebar, _: &DraggedItem, _, cx| sidebar.drop_item(cx)))
                    .child(row),
            );
        }
        let calendar = self
            .row(SidebarItem::Calendar, cx)
            .placed(self.pane.place(&["sidebar-calendar"], cx));
        let visibility = &self.pane.settings(cx).ui.sidebar_visibility;
        let options = visibility.is_visible(SidebarItem::Calendar);
        let options = options.then(|| calendar_options(&self.pane, cx));
        let section = section.element(calendar.options(options));
        super::frame(&self.pane, vec![section.into_any_element()], cx)
    }
}

use glyph_core::api::DatabaseViewDefinition;
use gpui::{
    AnyElement, Context, Entity, FocusHandle, FontWeight, IntoElement, KeyDownEvent, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};

use super::view_names::stepped_view;
use crate::{
    assets::IconName,
    databases::{
        name_field::{NameField, NameFieldEvent},
        state::Collections,
    },
    t,
    theme::{ActiveTheme as _, motion},
    ui::{
        DropdownMenu, FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, IconButton,
        animate,
    },
};

const TAB_HEIGHT: f32 = 28.;
const LABEL_WIDTH: f32 = 132.;
const CLUSTER_WIDTH: f32 = 500.;
pub(super) const BOARD: &str = "board";
pub(super) const TABLE: &str = "table";
const GROUP: &str = "collection-view-tabs";

struct Renaming {
    view: String,
    field: Entity<NameField>,
    _events: Subscription,
}

pub struct ViewTabs {
    pub(super) collections: Entity<Collections>,
    renaming: Option<Renaming>,
    focus: FocusHandle,
    _changes: Subscription,
}

impl ViewTabs {
    pub fn new(collections: Entity<Collections>, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: cx.observe(&collections, |_, _, cx| cx.notify()),
            collections,
            renaming: None,
            focus: cx.focus_handle(),
        }
    }

    pub(super) fn start_rename(&mut self, view: &str, window: &mut Window, cx: &mut Context<Self>) {
        let active = self.collections.read(cx).active().cloned();
        let views = active
            .iter()
            .flat_map(|active| &active.document.database.views);
        let Some(known) = views.into_iter().find(|known| known.id == view) else {
            return;
        };
        let name = SharedString::from(known.name.clone());
        let field = cx.new(|cx| NameField::new(name, window, cx));
        let events = cx.subscribe(&field, |tabs, _, event, cx| {
            let renamed = tabs.renaming.take();
            if let (Some(renamed), NameFieldEvent::Commit(name)) = (renamed, event) {
                tabs.rename(renamed.view, name.trim().to_owned(), cx);
            }
            cx.notify();
        });
        self.renaming = Some(Renaming {
            view: view.to_owned(),
            field,
            _events: events,
        });
        cx.notify();
    }

    fn render_field(&self, renaming: &Renaming, cx: &Context<Self>) -> AnyElement {
        let theme = cx.theme();
        div()
            .flex_none()
            .w(px(140.))
            .h(px(TAB_HEIGHT))
            .px(px(10.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(theme.colors.border_focus)
            .bg(theme.colors.bg_primary)
            .child(renaming.field.clone())
            .into_any_element()
    }

    fn render_tab(
        &self,
        view: &DatabaseViewDefinition,
        selected: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        if let Some(renaming) = &self.renaming
            && renaming.view == view.id
        {
            return self.render_field(renaming, cx);
        }
        let shown = animate(
            format!("view-tab-{}", view.id),
            if selected { 1. } else { 0. },
            (motion::BASE, motion::Curve::Ease),
            window,
            cx,
        );
        let theme = cx.theme();
        let colors = theme.colors;
        let icon = match view.layout.as_str() {
            BOARD => IconName::LayoutThreeColumnIcon,
            _ => IconName::TableIcon,
        };
        let (icon_color, color) = match selected {
            true => (colors.text_secondary, colors.text_primary),
            false => (colors.text_tertiary, colors.text_secondary),
        };
        let (id, renamed) = (view.id.clone(), view.id.clone());
        let for_test = view.id.clone();
        div()
            .id(SharedString::from(view.id.clone()))
            .debug_selector(move || format!("view-{for_test}"))
            .relative()
            .flex()
            .flex_none()
            .h(px(TAB_HEIGHT))
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .bg(colors.state_on.opacity(shown))
            .text_color(color)
            .when(selected, |tab| tab.track_focus(&self.focus).tab_index(0))
            .inner_focus_ring(cx)
            .when(!selected, |tab| {
                tab.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                    .hover(move |style| style.text_color(colors.text_primary))
            })
            .child(Icon::new(icon).size(theme.scale.icon.sm).color(icon_color))
            .child(
                div()
                    .max_w(px(LABEL_WIDTH))
                    .truncate()
                    .child(view.name.clone()),
            )
            .on_click(
                cx.listener(move |tabs, event: &gpui::ClickEvent, window, cx| {
                    match event.click_count() {
                        2 => tabs.start_rename(&renamed, window, cx),
                        _ => {
                            tabs.select(&id, cx);
                            tabs.focus.focus(window, cx);
                        }
                    }
                }),
            )
            .hinted(view.name.clone())
            .into_any_element()
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if self.renaming.is_some() || !self.focus.is_focused(window) {
            return;
        }
        let collections = self.collections.read(cx);
        let next = collections.active().and_then(|active| {
            let current = collections.selected_view()?;
            let views = &active.document.database.views;
            stepped_view(views, current, &event.keystroke.key)
        });
        if let Some(next) = next {
            cx.stop_propagation();
            self.select(&next, cx);
            self.focus.focus(window, cx);
        }
    }
}

impl Render for ViewTabs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collections = self.collections.read(cx);
        let Some(active) = collections.active().cloned() else {
            return div();
        };
        let selected = collections.selected_view().map(str::to_owned);
        let views = &active.document.database.views;
        let tabs: Vec<_> = views
            .iter()
            .map(|view| self.render_tab(view, selected.as_ref() == Some(&view.id), window, cx))
            .collect();
        let theme = cx.theme();
        let quiet = theme.colors.text_tertiary;
        let shown = self.focus.contains_focused(window, cx);
        let (this, menu_for) = (cx.entity(), active.clone());
        let menu = DropdownMenu::new(
            "view-options",
            IconButton::new("view-options-trigger", IconName::MoreHorizontalIcon)
                .width(px(20.))
                .color(quiet)
                .hint(t!("collections.viewMenu.options")),
            move |_, cx| this.update(cx, |tabs, cx| tabs.view_menu(&menu_for, cx)),
        );
        div()
            .group(GROUP)
            .flex()
            .min_w_0()
            .max_w(px(CLUSTER_WIDTH))
            .ml(px(-8.))
            .items_center()
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .on_key_down(cx.listener(Self::on_key))
            .child(
                div()
                    .id("view-tabs")
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(2.))
                    .overflow_x_scroll()
                    .children(tabs),
            )
            .child(
                div().flex_none().ml(px(2.)).child(
                    IconButton::new("add-view", IconName::Add)
                        .color(quiet)
                        .hint(t!("collections.addView"))
                        .on_click(cx.listener(|tabs, _, _, cx| tabs.add_view(cx))),
                ),
            )
            .child(
                div()
                    .flex_none()
                    .when(!shown, |menu| {
                        menu.opacity(0.)
                            .group_hover(GROUP, |style| style.opacity(1.))
                    })
                    .child(menu),
            )
    }
}

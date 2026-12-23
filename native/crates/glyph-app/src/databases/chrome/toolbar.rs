use gpui::{
    Anchor, App, ClickEvent, Context, Entity, FontWeight, Hsla, IntoElement, Render, RenderOnce,
    Role, SharedString, Subscription, Window, div, prelude::*, px,
};

use super::search::Search;
use crate::{
    assets::IconName,
    databases::{display::DisplayPanel, state::Collections},
    t,
    theme::ActiveTheme as _,
    ui::{
        FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, Named as _, Selectable,
        popover,
    },
};

const PANEL_GAP: f32 = 8.;

pub struct Toolbar {
    collections: Entity<Collections>,
    search: Entity<Search>,
    panel: Entity<DisplayPanel>,
    is_open: bool,
    _changes: Subscription,
}

#[derive(IntoElement)]
struct FilledButton {
    id: SharedString,
    icon: IconName,
    label: SharedString,
    hint: SharedString,
    weight: FontWeight,
    ink: Hsla,
    is_open: bool,
}

impl Selectable for FilledButton {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl FilledButton {
    fn frame(self, cx: &App) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme();
        let colors = theme.colors;
        let (fill, ink) = match self.is_open {
            true => (colors.bg_active, colors.text_primary),
            false => (colors.search_field_bg, self.ink),
        };
        div()
            .id(self.id.clone())
            .debug_selector(move || self.id.to_string())
            .relative()
            .flex()
            .flex_none()
            .h(px(28.))
            .items_center()
            .gap(px(6.))
            .pl(px(9.))
            .pr(px(11.))
            .rounded(theme.radius.md)
            .bg(fill)
            .text_size(theme.scale.text.sm)
            .font_weight(self.weight)
            .text_color(ink)
            .hover_fill(HoverFill::new(colors.bg_active, theme.radius.md))
            .hover(move |style| style.text_color(colors.text_primary))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(Icon::new(self.icon).size(theme.scale.icon.sm))
            .child(self.label.clone())
            .when(!self.is_open, |button| button.hinted(self.hint))
            .named(Role::Button, self.label)
    }
}

impl RenderOnce for FilledButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        self.frame(cx)
    }
}

impl Toolbar {
    pub fn new(
        collections: Entity<Collections>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            search: cx.new(|cx| Search::new(collections.clone(), window, cx)),
            panel: cx.new(|cx| DisplayPanel::new(collections.clone(), window, cx)),
            _changes: cx.observe(&collections, |_, _, cx| cx.notify()),
            collections,
            is_open: false,
        }
    }

    pub fn set_open(&mut self, open: bool, cx: &mut Context<Self>) {
        self.is_open = open;
        self.panel.update(cx, |panel, cx| panel.collapse(cx));
        cx.notify();
    }

    fn create_note(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.collections
            .update(cx, |collections, cx| collections.create_row(None, cx))
            .detach();
    }
}

impl Render for Toolbar {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let colors = cx.theme().colors;
        let display = FilledButton {
            id: "display-options".into(),
            icon: IconName::SlidersVerticalIcon,
            label: t!("collections.viewOptions.display"),
            hint: t!("collections.viewOptions.display"),
            weight: FontWeight::NORMAL,
            ink: colors.text_secondary,
            is_open: self.is_open,
        };
        let create = FilledButton {
            id: "new-collection-note".into(),
            icon: IconName::Add,
            label: t!("collections.newNote"),
            hint: t!("sidebar.newNote"),
            weight: FontWeight::MEDIUM,
            ink: colors.text_primary,
            is_open: false,
        };
        let (toolbar, panel) = (cx.entity(), self.panel.clone());
        let create = create.frame(cx).on_click(cx.listener(Self::create_note));
        div()
            .flex()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap(px(4.))
            .child(self.search.clone())
            .child(
                popover("display-popover")
                    .offset(px(PANEL_GAP))
                    .anchor(Anchor::TopRight)
                    .open(self.is_open)
                    .on_open_change(move |open, _, cx| {
                        toolbar.update(cx, |toolbar, cx| toolbar.set_open(*open, cx));
                    })
                    .trigger(display)
                    .content(move |_, _, _| panel.clone()),
            )
            .child(create)
    }
}

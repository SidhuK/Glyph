use std::rc::Rc;

use glyph_core::settings::SidebarItem;
use gpui::{
    AnyElement, App, Context, ElementId, IntoElement, Render, RenderOnce, SharedString, Window,
    div, prelude::*, px,
};

use crate::{
    assets::IconName,
    settings::parts::{Label, ROW_INSET, RowPlace},
    t,
    theme::{ActiveTheme as _, ring},
    ui::{Hint, Hinted as _, Homes as _, Icon, RevealsFocus as _, Switch, carry},
};

const HEIGHT: f32 = 37.;
const INSET: f32 = 8.;
const HANDLE_WIDTH: f32 = 16.;
const PLACEHOLDER_OPACITY: f32 = 0.34;
const GHOST_WIDTH: f32 = 320.;

type ShowHandler = Rc<dyn Fn(bool, &mut Window, &mut App)>;

fn icon(item: SidebarItem) -> IconName {
    match item {
        SidebarItem::Agent => IconName::AiBrain04Icon,
        SidebarItem::NewNote | SidebarItem::NewCanvas => IconName::PlusSignIcon,
        SidebarItem::Inbox => IconName::InboxIcon,
        SidebarItem::AllNotes => IconName::Files02Icon,
        SidebarItem::Archive => IconName::Archive03Icon,
        SidebarItem::Databases => IconName::Database01Icon,
        SidebarItem::Tasks => IconName::CheckmarkSquare02Icon,
        SidebarItem::Connections => IconName::ChartRelationshipIcon,
        SidebarItem::Calendar => IconName::CalendarsIcon,
        SidebarItem::Search => IconName::SearchIcon,
        SidebarItem::PeriodNotes => IconName::Calendar03Icon,
        SidebarItem::QuickNote => IconName::StickyNote03Icon,
        SidebarItem::Templates => IconName::Layout01Icon,
        SidebarItem::GitSync => IconName::Refresh04Icon,
    }
}

#[derive(Clone)]
pub(super) struct DraggedItem {
    pub item: SidebarItem,
    label: SharedString,
}

impl Render for DraggedItem {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let mut shadow = theme.floating_shadow();
        shadow.push(ring(0.5, colors.border_default));
        div()
            .flex()
            .w(px(GHOST_WIDTH))
            .h(px(HEIGHT))
            .px(px(INSET))
            .items_center()
            .gap(px(8.))
            .rounded(theme.radius.lg)
            .bg(colors.bg_primary)
            .shadow(shadow)
            .font_family(theme.fonts.ui.clone())
            .child(
                Icon::new(IconName::DragDropVerticalIcon)
                    .size(theme.scale.icon.sm)
                    .color(colors.text_tertiary),
            )
            .child(
                Icon::new(icon(self.item))
                    .size(theme.scale.icon.md)
                    .color(colors.text_secondary),
            )
            .child(Label::new(self.label.clone()))
    }
}

#[derive(IntoElement)]
pub(super) struct ItemRow {
    item: SidebarItem,
    label: SharedString,
    is_visible: bool,
    is_draggable: bool,
    is_held: bool,
    place: RowPlace,
    options: Option<AnyElement>,
    on_show: ShowHandler,
}

impl ItemRow {
    pub fn new(
        item: SidebarItem,
        label: SharedString,
        is_visible: bool,
        on_show: impl Fn(bool, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            item,
            label,
            is_visible,
            is_draggable: false,
            is_held: false,
            place: RowPlace::default(),
            options: None,
            on_show: Rc::new(on_show),
        }
    }

    pub fn draggable(mut self, is_held: bool) -> Self {
        self.is_draggable = true;
        self.is_held = is_held;
        self
    }

    pub fn placed(mut self, place: RowPlace) -> Self {
        self.place = place;
        self
    }

    pub fn options(mut self, options: Option<impl IntoElement>) -> Self {
        self.options = options.map(IntoElement::into_any_element);
        self
    }

    fn handle(&self, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let dragged = DraggedItem {
            item: self.item,
            label: self.label.clone(),
        };
        let key = ElementId::from(self.label.clone());
        div()
            .id("drag-handle")
            .flex()
            .flex_none()
            .w(px(HANDLE_WIDTH))
            .h(px(24.))
            .items_center()
            .justify_center()
            .cursor_grab()
            .text_color(colors.text_tertiary)
            .hover(move |style| style.text_color(colors.text_secondary))
            .child(Icon::new(IconName::DragDropVerticalIcon).size(theme.scale.icon.sm))
            .relative()
            .homes(&key, false, 1., cx)
            .on_drag(dragged, move |dragged, grip, window, cx| {
                carry(key.clone(), dragged.clone(), grip, window, cx)
            })
            .hinted(Hint::new(t!(
                "settings.sidebar:reorder",
                label = self.label.clone()
            )))
    }
}

impl RenderOnce for ItemRow {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let row_focus = div().reveals_focus("switch", window, cx);
        let handle = self.is_draggable.then(|| self.handle(cx));
        let (marker, outline) = (self.place.marker(), self.place.outline(cx));
        let theme = cx.theme();
        let colors = theme.colors;
        let is_pinned = !self.is_draggable;
        let on_show = self.on_show;
        let icon_color = if self.is_visible {
            colors.text_secondary
        } else {
            colors.text_tertiary
        };
        let row = div()
            .flex()
            .min_h(px(HEIGHT))
            .pl(px(INSET))
            .pr(px(ROW_INSET))
            .items_center()
            .gap(px(8.))
            .when(is_pinned, |row| row.pl(px(INSET + HANDLE_WIDTH + 8.)))
            .children(handle)
            .child(
                Icon::new(icon(self.item))
                    .size(theme.scale.icon.md)
                    .color(icon_color),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .child(Label::new(self.label.clone())),
            )
            .child(
                Switch::new("shown", self.is_visible, move |checked, window, cx| {
                    on_show(checked, window, cx);
                })
                .slim()
                .name(self.label.clone()),
            );
        row_focus
            .id(self.item.as_str())
            .flex()
            .flex_col()
            .when(self.is_held, |row| row.opacity(PLACEHOLDER_OPACITY))
            .child(marker)
            .child(row)
            .children(self.options)
            .children(outline)
            .when(!is_pinned, |row| {
                row.child(
                    div()
                        .absolute()
                        .left(px(INSET))
                        .right(px(ROW_INSET))
                        .bottom_0()
                        .h(px(1.))
                        .bg(colors.border_light),
                )
            })
    }
}

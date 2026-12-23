use std::rc::Rc;

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, MouseButton, MouseDownEvent, SharedString,
    Window, div, prelude::*, px,
};
use gpui_base::Selectable;

use super::{Board, Lane, lane::LANE};
use crate::{
    assets::IconName,
    databases::lane_icon::{LaneIconSize, LaneKind},
    t,
    theme::{ActiveTheme as _, TextColor},
    ui::{
        ColorRibbon, DropdownMenu, FloatingSurface, FocusRing as _, Hinted as _, HoverFill,
        HoverFilled as _, Icon, IconButton, Menu, MenuItem, popover, show_context_menu,
    },
};

const DOT: f32 = 8.;
const DOT_MARGIN: f32 = 3.;

#[derive(IntoElement)]
struct LaneTitle {
    content: AnyElement,
    label: SharedString,
    is_open: bool,
}

impl Selectable for LaneTitle {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl RenderOnce for LaneTitle {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let hover = theme.colors.bg_hover;
        div()
            .id("lane-title")
            .min_w_0()
            .max_w_full()
            .py(px(4.))
            .px(px(6.))
            .rounded(theme.radius.md)
            .cursor_pointer()
            .hover_fill(HoverFill::new(hover, theme.radius.md))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(self.content)
            .hinted(t!("collections.laneMenu.setColor", lane = self.label))
    }
}

impl Board {
    fn set_lane_color(&mut self, lane: &str, color: Option<TextColor>, cx: &mut Context<Self>) {
        let color = color.map(|color| color.id().to_owned());
        let (lane, is_status) = (lane.to_owned(), self.kind() == LaneKind::Status);
        self.collections
            .update(cx, |collections, cx| match is_status {
                true => collections.set_status_color(lane, color, cx),
                false => collections.set_lane_color(lane, color, cx),
            });
    }

    pub(super) fn render_lane_title(&self, lane: &Lane, cx: &mut Context<Self>) -> AnyElement {
        let kind = self.kind();
        let collections = self.collections.read(cx);
        let theme = cx.theme();
        let empty = Default::default();
        let lane_colors = self
            .active()
            .map_or(&empty, |active| &active.view.board_lane_colors);
        let tone = kind.tone(&lane.id, collections.status_colors(), lane_colors, theme);
        let size = LaneIconSize {
            glyph: match kind {
                LaneKind::Priority => theme.scale.icon.md,
                _ => theme.scale.icon.sm,
            },
            dot: DOT,
            margin: DOT_MARGIN,
        };
        let content = div()
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(7.))
            .child(kind.icon(&lane.id, tone, size, cx))
            .child(div().min_w_0().truncate().child(kind.label(&lane.label)))
            .into_any_element();
        if kind == LaneKind::Priority {
            return content;
        }
        let trigger = LaneTitle {
            content,
            label: lane.label.clone(),
            is_open: false,
        };
        let (board, id) = (cx.entity(), lane.id.clone());
        let colors = popover("lane-color")
            .trigger(trigger)
            .content(move |_, _, _| {
                let (board, id) = (board.clone(), id.clone());
                let ribbon = ColorRibbon::new(move |color, _, cx| {
                    board.update(cx, |board, cx| board.set_lane_color(&id, color, cx));
                });
                FloatingSurface::new().p(px(4.)).child(ribbon)
            });
        div().min_w_0().child(colors).into_any_element()
    }

    fn lane_menu(&self, lane: &Rc<Lane>, cx: &Context<Self>) -> Menu {
        let mut menu = Menu::new();
        let group = self.active().and_then(|active| active.group.as_ref());
        if group.is_some_and(|group| group.can_manage_lanes()) {
            let (board, renamed) = (cx.entity(), lane.clone());
            let label = t!("collections.laneMenu.rename", lane = lane.label.clone());
            let rename = MenuItem::new(label, move |window, cx| {
                board.update(cx, |board, cx| board.rename_lane(&renamed, window, cx));
            });
            menu = menu
                .item(rename.icon(Icon::new(IconName::Edit)))
                .separator();
        }
        let lanes = self.lanes.iter().filter(|lane| !Self::is_empty_lane(lane));
        let lanes: Vec<_> = lanes.collect();
        let current = lanes.iter().position(|other| other.id == lane.id);
        for (index, target) in lanes.iter().enumerate() {
            let icon = match current {
                Some(current) if index == current => IconName::Location01Icon,
                Some(current) if index < current => IconName::ArrowLeft02Icon,
                _ => IconName::ArrowRight02Icon,
            };
            let label = t!(
                "collections.laneMenu.position",
                position = index + 1,
                lane = target.label.clone()
            );
            let (board, moved) = (cx.entity(), lane.id.clone());
            let item = MenuItem::new(label, move |_, cx| {
                board.update(cx, |board, cx| {
                    let shown = board.lane_ids();
                    board.collections.update(cx, |collections, cx| {
                        collections.move_lane(moved.clone(), index, shown, cx);
                    });
                });
            });
            menu = menu.item(item.icon(Icon::new(icon)).disabled(Some(index) == current));
        }
        menu
    }

    fn rename_lane(&mut self, lane: &Lane, window: &mut Window, cx: &mut Context<Self>) {
        let (id, label, shown) = (lane.id.clone(), lane.label.clone(), self.lane_ids());
        self.collections.update(cx, |collections, cx| {
            collections.ask_lane_name(id, label, shown, window, cx);
        });
    }

    pub(super) fn render_lane_handle(
        &self,
        lane: &Rc<Lane>,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if Self::is_empty_lane(lane) {
            return None;
        }
        let theme = cx.theme();
        let button = IconButton::new("lane-handle", IconName::MoreHorizontalIcon)
            .size(px(24.))
            .icon_size(theme.scale.icon.md)
            .color(theme.colors.text_tertiary)
            .revealed_by(LANE)
            .hint(t!(
                "collections.laneMenu.options",
                lane = lane.label.clone()
            ));
        let (board, opened) = (cx.entity(), lane.clone());
        let clicked = lane.clone();
        let menu = DropdownMenu::new("lane-menu", button, move |_, cx| {
            board.update(cx, |board, cx| board.lane_menu(&opened, cx))
        });
        let handle = div()
            .id("lane-menu-handle")
            .flex_none()
            .font_weight(FontWeight::NORMAL)
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |board, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let menu = board.lane_menu(&clicked, cx);
                    show_context_menu(menu, event.position, window, cx);
                }),
            )
            .child(menu.anchor(gpui::Anchor::TopRight));
        Some(handle.into_any_element())
    }
}

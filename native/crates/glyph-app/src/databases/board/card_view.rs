use std::rc::Rc;

use glyph_core::databases::board::EMPTY_LANE_ID;
use gpui::{
    AnyElement, ClickEvent, Context, ElementId, IntoElement, KeyDownEvent, MouseButton,
    MouseDownEvent, Role, SharedString, Window, div, prelude::*, px,
};

use super::{
    Board, Lane,
    card::{CARD, CardLook, render_face},
    drag::{DraggedCard, card_fill},
    face::CardFace,
    geometry::LANE_WIDTH,
};
use crate::{
    t,
    theme::{ActiveTheme as _, ring},
    ui::{
        FocusRing as _, Hinted as _, Homes as _, Menu, MenuItem, Named as _, carry,
        show_context_menu,
    },
};

const HELD_OPACITY: f32 = 0.34;

impl Board {
    fn card_menu(&self, lane: &Lane, face: &CardFace, cx: &Context<Self>) -> Menu {
        let (board, path) = (cx.entity(), face.path.clone());
        let opened = path.clone();
        let mut menu = Menu::new().item(MenuItem::new(
            t!("collections.boardCard.openNote"),
            move |_, cx| board.update(cx, |board, cx| board.open(&opened, cx)),
        ));
        let row = self.collections.read(cx).rows().find(&path).cloned();
        let group = self.active().and_then(|active| active.group.clone());
        let (Some(row), Some(group)) = (row, group) else {
            return menu;
        };
        let held = group.lane_ids(&row);
        let others = self.lanes.iter().filter(|other| {
            other.id != lane.id && held.iter().all(|held| *held != other.id.as_ref())
        });
        for (index, other) in others.enumerate() {
            if index == 0 {
                menu = menu.separator();
            }
            let label = t!("collections.boardCard.moveTo", lane = other.label.clone());
            let (board, path) = (cx.entity(), path.clone());
            let (source, target) = (lane.id.clone(), other.id.clone());
            menu = menu.item(MenuItem::new(label, move |_, cx| {
                board.update(cx, |board, cx| {
                    let (path, source) = (path.clone(), source.clone());
                    board.move_card(path, source, target.clone(), None, cx);
                });
            }));
        }
        menu
    }

    pub(super) fn render_card(
        &mut self,
        lane: &Rc<Lane>,
        index: usize,
        look: &CardLook,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let face = lane.faces[index].clone();
        let path = face.path.clone();
        let is_selected = self.collections.read(cx).selected_row() == Some(&path);
        let is_held = self.is_held(lane, &path, cx);
        let is_target = self.is_aimed_at_card(lane, &path, cx);
        let picture = face.cover.as_ref().and_then(|cover| {
            self.covers
                .update(cx, |covers, cx| covers.picture(cover, cx))
        });
        let theme = cx.theme();
        let (colors, radius) = (theme.colors, theme.radius.r8);
        let selected_ring = is_selected.then(|| theme.selected_ring());
        let fill = card_fill(cx);
        let outline = div()
            .absolute()
            .inset_0()
            .rounded(radius)
            .border_1()
            .border_color(colors.border_default)
            .group_hover(CARD, move |style| style.border_color(colors.border_strong));
        let target_line = is_target.then(|| {
            div()
                .absolute()
                .top(px(-2.))
                .left_0()
                .right_0()
                .h(px(2.))
                .bg(colors.interactive_accent)
        });
        let dragged = DraggedCard {
            face: face.clone(),
            lane: lane.id.clone(),
            look: look.clone(),
            picture: picture.clone(),
        };
        let board = cx.entity().downgrade();
        let (clicked, pressed) = (path.clone(), path.clone());
        let held_in = lane.id.clone();
        let settled = self.carry.focus_of(lane, &path).cloned();
        let focus = settled.unwrap_or_else(|| self.card_focus(lane, &path, window, cx));
        self.focus_added(lane, &path, &focus, window, cx);
        let (menu_lane, menu_face) = (lane.clone(), face.clone());
        let for_test = format!("card-{}-{path}", lane.id);
        let key = ElementId::from(SharedString::from(for_test.clone()));
        div()
            .id(key.clone())
            .debug_selector(move || for_test)
            .group(CARD)
            .absolute()
            .top(lane.stack.top(index))
            .left_0()
            .w(px(LANE_WIDTH))
            .h(face.height)
            .rounded(radius)
            .bg(fill)
            .when_some(selected_ring, |card, ring| card.shadow(ring))
            .when(is_held, |card| {
                card.shadow(vec![ring(1., colors.border_default)])
            })
            .homes(&key, is_held, HELD_OPACITY, cx)
            .track_focus(&focus.tab_index(0).tab_stop(true))
            .focus_ring(cx)
            .on_key_down(cx.listener(move |board, event: &KeyDownEvent, window, cx| {
                if event.keystroke.modifiers.modified() {
                    return;
                }
                match event.keystroke.key.as_str() {
                    "enter" => board.open(&pressed, cx),
                    "space" => {
                        board.select(&pressed, cx);
                        board.pick_up(&held_in, &pressed, window, cx);
                    }
                    _ => return,
                }
                cx.stop_propagation();
            }))
            .on_click(cx.listener(
                move |board, event: &ClickEvent, _, cx| match event.click_count() {
                    _ if event.is_keyboard() => {}
                    1 => board.select(&clicked, cx),
                    _ => board.open(&clicked, cx),
                },
            ))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |board, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    let menu = board.card_menu(&menu_lane, &menu_face, cx);
                    show_context_menu(menu, event.position, window, cx);
                }),
            )
            .on_drag(dragged, move |dragged, grip, window, cx| {
                if let Some(board) = board.upgrade() {
                    board.update(cx, |board, _| board.hold(dragged));
                }
                carry(key.clone(), dragged.ghost(), grip, window, cx)
            })
            .child(render_face(&face, look, picture, is_selected, cx))
            .child(outline)
            .children(target_line)
            .hinted(t!("collections.boardCard.openHint"))
            .named(Role::Button, face.title.clone())
            .aria_selected(is_selected)
            .into_any_element()
    }

    pub(super) fn is_empty_lane(lane: &Lane) -> bool {
        lane.id == EMPTY_LANE_ID
    }
}

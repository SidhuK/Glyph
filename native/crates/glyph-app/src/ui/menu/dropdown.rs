use std::{cell::Cell, rc::Rc};

use gpui::{
    Anchor, App, Bounds, ElementId, IntoElement, Pixels, RenderOnce, StyleRefinement, Styled,
    Window, canvas, div, prelude::*, px,
};
use gpui_base::{Selectable, StyledExt as _};

use super::{
    item::Menu,
    view::{MIN_WIDTH, MenuStart, MenuView},
};
use crate::ui::WindowDrag as _;
use crate::ui::popover;

const SELECT_MIN_WIDTH: f32 = 160.;

type MenuBuilder = Rc<dyn Fn(&mut Window, &mut App) -> Menu>;

#[derive(IntoElement)]
pub struct DropdownMenu<T: Selectable + IntoElement + 'static> {
    id: ElementId,
    trigger: T,
    anchor: Anchor,
    match_trigger: bool,
    menu_width: Pixels,
    style: StyleRefinement,
    build: MenuBuilder,
}

impl<T: Selectable + IntoElement + 'static> DropdownMenu<T> {
    pub fn new(
        id: impl Into<ElementId>,
        trigger: T,
        build: impl Fn(&mut Window, &mut App) -> Menu + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            trigger,
            anchor: Anchor::TopLeft,
            match_trigger: false,
            menu_width: px(0.),
            style: StyleRefinement::default(),
            build: Rc::new(build),
        }
    }

    pub fn anchor(mut self, anchor: Anchor) -> Self {
        self.anchor = anchor;
        self
    }

    pub fn menu_width(mut self, width: Pixels) -> Self {
        self.menu_width = width;
        self
    }

    pub fn match_trigger_width(mut self) -> Self {
        self.match_trigger = true;
        self
    }
}

impl<T: Selectable + IntoElement + 'static> Styled for DropdownMenu<T> {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl<T: Selectable + IntoElement + 'static> RenderOnce for DropdownMenu<T> {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let bounds = window.use_keyed_state((self.id.clone(), "bounds"), cx, |_, _| {
            Rc::<Cell<Bounds<Pixels>>>::default()
        });
        let bounds = bounds.read(cx).clone();
        let measured = bounds.clone();
        let (build, match_trigger, menu_width) = (self.build, self.match_trigger, self.menu_width);
        div()
            .keeps_window_still()
            .relative()
            .refine_style(&self.style)
            .child(
                popover(self.id)
                    .like_menu()
                    .anchor(self.anchor)
                    .refine_style(&self.style)
                    .trigger(self.trigger)
                    .content(move |_, window, cx| {
                        let popover = cx.entity().downgrade();
                        window.use_keyed_state("menu", cx, |window, cx| {
                            let dismiss = Rc::new(move |window: &mut Window, cx: &mut App| {
                                if let Some(popover) = popover.upgrade() {
                                    popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                                }
                            });
                            let width = if match_trigger {
                                bounds.get().size.width.max(px(SELECT_MIN_WIDTH))
                            } else {
                                menu_width.max(px(MIN_WIDTH))
                            };
                            let start = match (window.last_input_was_keyboard(), match_trigger) {
                                (true, _) => MenuStart::CheckedOrFirst,
                                (false, true) => MenuStart::Checked,
                                (false, false) => MenuStart::Unlit,
                            };
                            let menu = build(window, cx);
                            let view = MenuView::new(menu, dismiss, cx)
                                .min_width(width)
                                .starting_at(start);
                            cx.on_next_frame(window, |view: &mut MenuView, window, cx| {
                                gpui::Focusable::focus_handle(view, cx).focus(window, cx);
                            });
                            view
                        })
                    }),
            )
            .child(
                canvas(move |area, _, _| measured.set(area), |_, _, _, _| {})
                    .absolute()
                    .inset_0(),
            )
    }
}

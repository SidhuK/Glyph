use std::rc::Rc;

use chrono::NaiveDate;
use gpui::{
    Anchor, App, AppContext as _, Context, ElementId, Entity, Focusable as _, IntoElement, Render,
    Subscription, Window, prelude::*, px,
};
use gpui_base::{Popover, PopoverState};

use crate::ui::{DatePicker, DatePickerEvent, FloatingSurface, Pressable, popover};

type Choose = Rc<dyn Fn(Option<NaiveDate>, &mut Window, &mut App)>;

pub struct DatePanel {
    picker: Entity<DatePicker>,
    _choice: Subscription,
}

impl DatePanel {
    fn new(
        value: Option<NaiveDate>,
        is_removable: bool,
        choose: Choose,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let picker = cx.new(|cx| {
            let picker = DatePicker::new(value, cx);
            match is_removable {
                true => picker.removable(),
                false => picker,
            }
        });
        let choice = cx.subscribe_in(&picker, window, move |_, _, event, window, cx| {
            let date = match event {
                DatePickerEvent::Selected(date) => Some(*date),
                DatePickerEvent::Removed => None,
            };
            choose(date, window, cx);
        });
        let focused = picker.clone();
        cx.on_next_frame(window, move |_, window, cx| {
            focused.focus_handle(cx).focus(window, cx);
        });
        Self {
            picker,
            _choice: choice,
        }
    }
}

impl Render for DatePanel {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        FloatingSurface::new().p(px(4.)).child(self.picker.clone())
    }
}

pub fn date_panel(
    value: Option<NaiveDate>,
    is_removable: bool,
    choose: impl Fn(Option<NaiveDate>, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut Context<PopoverState>,
) -> Entity<DatePanel> {
    let popover = cx.entity().downgrade();
    window.use_keyed_state("date-panel", cx, move |window, cx| {
        let pick: Choose = Rc::new(move |date, window: &mut Window, cx: &mut App| {
            if let Some(popover) = popover.upgrade() {
                popover.update(cx, |popover, cx| popover.dismiss(window, cx));
            }
            choose(date, window, cx);
        });
        DatePanel::new(value, is_removable, pick, window, cx)
    })
}

pub fn date_popover(
    id: impl Into<ElementId>,
    trigger: Pressable,
    value: Option<NaiveDate>,
    choose: impl Fn(Option<NaiveDate>, &mut Window, &mut App) + 'static,
) -> Popover {
    popover(id)
        .anchor(Anchor::TopLeft)
        .offset(px(6.))
        .trigger(trigger)
        .content(move |_, window, cx| date_panel(value, value.is_some(), choose, window, cx))
}

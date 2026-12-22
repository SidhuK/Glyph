use chrono::NaiveDate;
use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};

use super::{row, section};
use crate::ui::{
    Chip, DatePicker, FloatingSurface, InlineRename, Priority, PriorityGlyph, PriorityValue,
    Status, StatusGlyph, StatusValue,
};

pub(super) struct Values {
    date: Entity<DatePicker>,
    rename: Entity<InlineRename>,
}

impl Values {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            date: cx
                .new(|cx| DatePicker::new(NaiveDate::from_ymd_opt(2026, 12, 24), cx).removable()),
            rename: cx.new(|cx| InlineRename::new("Untitled note", "Name", window, cx)),
        }
    }
}

impl Render for Values {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let tags = [
            "ideas",
            "work",
            "home",
            "planning",
            "sample",
            "area/health",
            "travel",
        ];
        let tags = tags.map(|tag| Chip::tag(tag, tag, cx).on_click(|_, _, _| {}));
        div()
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(section("Tags", row().children(tags), cx))
            .child(section(
                "Status",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(row().children(Status::ALL.map(|status| StatusValue::new(status.id()))))
                    .child(
                        row().children(Status::ALL.map(|status| StatusGlyph::new(Some(status)))),
                    ),
                cx,
            ))
            .child(section(
                "Priority",
                div()
                    .flex()
                    .flex_col()
                    .gap(px(8.))
                    .child(
                        row().children(
                            Priority::ALL.map(|priority| PriorityValue::new(priority.id())),
                        ),
                    )
                    .child(row().children(
                        Priority::ALL.map(|priority| PriorityGlyph::new(Some(priority))),
                    )),
                cx,
            ))
            .child(section(
                "Date picker",
                row().child(FloatingSurface::new().p(px(4.)).child(self.date.clone())),
                cx,
            ))
            .child(section("Inline rename", self.rename.clone(), cx))
    }
}

use glyph_core::api::DatabaseCellValue;
use gpui::{
    AnyElement, App, Context, FontWeight, Hsla, IntoElement, Pixels, RenderOnce, Role,
    SharedString, Window, div, prelude::*, px,
};
use gpui_base::Selectable;

use super::CellInput;
use crate::{
    assets::IconName,
    databases::{
        lane_icon::{status_glyph, status_tone},
        table::{ROW_HEIGHT, Table, row::ROW, values::column_values},
    },
    t,
    theme::ActiveTheme as _,
    ui::{
        FocusRing as _, Hinted as _, Icon, Named as _, Priority, PriorityGlyph, Status,
        WorkflowKind, WorkflowPicker,
    },
};

const FAINT: f32 = 0.4;
const STATUS_SLOT: f32 = 14.;

#[derive(IntoElement)]
struct OptionTrigger {
    kind: WorkflowKind,
    value: SharedString,
    label: SharedString,
    hint: SharedString,
    name: SharedString,
    tone: Hsla,
    size: Pixels,
    is_empty: bool,
    is_icon_only: bool,
    is_trailing: bool,
    is_open: bool,
}

impl Selectable for OptionTrigger {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl RenderOnce for OptionTrigger {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let icon = match self.kind {
            WorkflowKind::Status if self.is_empty => Icon::new(IconName::DashedLineCircleIcon)
                .size(self.size)
                .color(self.tone)
                .into_any_element(),
            WorkflowKind::Status => {
                status_glyph(&self.value, self.tone, self.size).into_any_element()
            }
            WorkflowKind::Priority => {
                let priority = Priority::from_value(&self.value).unwrap_or(Priority::No);
                PriorityGlyph::new(Some(priority))
                    .size(self.size)
                    .into_any_element()
            }
        };
        let is_blank = self.is_empty && !self.is_open;
        let shows_label =
            !self.is_icon_only && !(self.kind == WorkflowKind::Status && self.is_empty);
        div()
            .id("option")
            .flex()
            .w_full()
            .h(px(ROW_HEIGHT))
            .min_w_0()
            .items_center()
            .cursor_pointer()
            .when(self.is_trailing, |trigger| trigger.justify_end())
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(6.))
                    .text_size(theme.scale.text.sm)
                    .font_weight(FontWeight::NORMAL)
                    .text_color(theme.colors.text_secondary)
                    .when(self.is_empty, |value| value.opacity(FAINT))
                    .when(is_blank, |value| {
                        value
                            .opacity(0.)
                            .group_hover(ROW, |style| style.opacity(FAINT))
                    })
                    .child(div().flex_none().child(icon))
                    .when(shows_label, |value| {
                        value.child(div().min_w_0().truncate().child(self.label))
                    }),
            )
            .hinted(self.hint)
            .named(Role::Button, self.name)
            .tab_index(0)
            .revealing_focus_ring(cx)
    }
}

impl Table {
    pub(super) fn render_option(
        &self,
        kind: WorkflowKind,
        input: &CellInput,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let value = SharedString::from(input.value.value_text.clone().unwrap_or_default());
        let is_set = !value.trim().is_empty();
        let colors = self.collections.read(cx).status_colors().clone();
        let theme = cx.theme();
        let (is_empty, label, hint) = match kind {
            WorkflowKind::Status => {
                let label = Status::from_value(&value).map_or(value.clone(), Status::label);
                let hint = match is_set {
                    true => label.clone(),
                    false => t!("collections.changeStatus"),
                };
                (!is_set, label, hint)
            }
            WorkflowKind::Priority => {
                let priority = Priority::from_value(&value);
                let is_empty = !is_set || priority == Some(Priority::No);
                let label = match (is_empty, priority) {
                    (true, _) => Priority::No.label(),
                    (false, Some(priority)) => priority.label(),
                    (false, None) => value.clone(),
                };
                (is_empty, label.clone(), label)
            }
        };
        let is_icon_only = input.column.is_status();
        let trigger = OptionTrigger {
            kind,
            tone: status_tone(&value, &colors, theme),
            size: match is_icon_only {
                true => px(STATUS_SLOT),
                false => theme.scale.icon.sm,
            },
            value: value.clone(),
            name: format!("{}: {label}", input.column.column.display_label()).into(),
            label,
            hint,
            is_empty,
            is_icon_only,
            is_trailing: !is_icon_only,
            is_open: false,
        };
        let (path, column) = (input.row.note_path.clone(), input.column.column.clone());
        let (listed, listing) = (self.collections.clone(), column.clone());
        let (colored, table) = (self.collections.clone(), cx.entity());
        let id = SharedString::from(format!("option-{}", column.id));
        let picker = WorkflowPicker::new(id, kind, value, trigger, move |value, _, cx| {
            let value = DatabaseCellValue::text(kind.id(), value);
            table.update(cx, |table, cx| table.save_now(&path, &column, value, cx));
        })
        .options(move |cx| column_values(listed.read(cx).rows().items(), &listing));
        let picker = match kind {
            WorkflowKind::Status => picker.colors(colors, move |status, color, _, cx| {
                let color = color.map(|color| color.id().to_owned());
                colored.update(cx, |collections, cx| {
                    collections.set_status_color(status, color, cx);
                });
            }),
            WorkflowKind::Priority => picker,
        };
        div()
            .relative()
            .flex_1()
            .min_w_0()
            .h_full()
            .child(picker)
            .children(self.render_receipt(input.row, &input.column.column, cx))
            .into_any_element()
    }
}

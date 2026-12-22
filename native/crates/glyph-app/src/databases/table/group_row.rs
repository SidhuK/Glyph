use gpui::{AnyElement, Context, FontWeight, IntoElement, div, prelude::*, px};

use super::{ROW_HEIGHT, Table, drag::DraggedRow, items::Group};
use crate::{
    assets::IconName,
    databases::lane_icon::{LaneIconSize, LaneKind},
    t,
    theme::{ActiveTheme as _, color::mix, ring},
    ui::IconButton,
};

const GROUP: &str = "table-group";
const STATUS_SLOT: f32 = 14.;

impl Table {
    pub(super) fn render_group(&self, group: &Group, cx: &mut Context<Self>) -> AnyElement {
        let Some(active) = self.active() else {
            return div().into_any_element();
        };
        let Some(column) = active.group.clone() else {
            return div().into_any_element();
        };
        let collections = self.collections.read(cx);
        let is_partial = collections.rows().has_more();
        let theme = cx.theme();
        let colors = theme.colors;
        let kind = LaneKind::of(&column);
        let label = kind.label(&group.label);
        let status_colors = collections.status_colors();
        let lane_colors = &active.view.board_lane_colors;
        let tone = kind.tone(&group.id, status_colors, lane_colors, theme);
        let size = LaneIconSize {
            glyph: theme.scale.icon.sm,
            dot: 6.,
            margin: 4.,
        };
        let count = match is_partial {
            true => format!("{}+", group.count),
            false => group.count.to_string(),
        };
        let band = if theme.is_dark() { 2.5 } else { 1.5 };
        let accent = colors.interactive_accent;
        let (over, edge) = (
            mix(accent, 10., colors.bg_secondary),
            mix(accent, 28., colors.border_light),
        );
        let icon = div()
            .flex()
            .flex_none()
            .items_center()
            .when(self.layout.has_status(), |slot| slot.min_w(px(STATUS_SLOT)))
            .child(kind.icon(&group.id, tone, size, cx));
        let lane = group.id.to_string();
        let add = IconButton::new("add-to-group", IconName::Add)
            .size(px(24.))
            .icon_size(theme.scale.icon.sm)
            .color(colors.text_tertiary)
            .hint(t!("collections.laneMenu.addNote", lane = label.clone()))
            .on_click(cx.listener(move |table, _, _, cx| {
                let lane = Some((column.clone(), lane.clone()));
                table
                    .collections
                    .update(cx, |collections, cx| collections.create_row(lane, cx));
            }));
        let target = group.id.clone();
        let left = self.scrolled();
        div()
            .id(gpui::SharedString::from(format!("group-{}", group.id)))
            .group(GROUP)
            .flex()
            .w_full()
            .h(px(ROW_HEIGHT))
            .items_center()
            .gap(px(8.))
            .pl(px(16.) + left)
            .pr(px(12.) + self.overflow() - left)
            .bg(mix(colors.text_primary, band, colors.bg_primary))
            .drag_over::<DraggedRow>(move |mut style, _, _, _| {
                style.box_shadow = Some(vec![ring(1., edge).inset()]);
                style.bg(over)
            })
            .on_drop(cx.listener(move |table, dragged: &DraggedRow, _, cx| {
                table.drop_row(dragged, target.clone(), None, cx);
            }))
            .child(icon)
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(theme.scale.text.sm)
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(colors.text_primary)
                    .child(label),
            )
            .child(
                div()
                    .flex_none()
                    .text_size(theme.scale.text.sm)
                    .text_color(colors.text_tertiary)
                    .child(count),
            )
            .child(
                div()
                    .ml_auto()
                    .opacity(0.)
                    .group_hover(GROUP, |style| style.opacity(1.))
                    .child(add),
            )
            .into_any_element()
    }
}

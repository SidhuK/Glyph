use glyph_core::tasks::display::{TaskDisplay, TaskGroupBy, TaskLayout, TaskOrderBy};
use gpui::{
    Anchor, App, Context, Entity, FontWeight, IntoElement, Render, SharedString, Window, div,
    prelude::*, px,
};

use super::tool_button;
use crate::{
    assets::IconName,
    databases::{option_row, outlined_select},
    i18n::translate,
    t,
    tasks::{pane::TasksPane, state::Tasks},
    theme::{ActiveTheme as _, color::fade},
    ui::{FloatingSurface, Icon, Pressable, SelectOption, Switch, popover},
};

const PANEL_WIDTH: f32 = 348.;
const CONTROL_WIDTH: f32 = 184.;
const TOGGLE_HEIGHT: f32 = 22.;

struct DisplayPanel {
    tasks: Entity<Tasks>,
}

impl DisplayPanel {
    fn change(
        tasks: &Entity<Tasks>,
        change: impl FnOnce(&mut TaskDisplay),
        window: &mut Window,
        cx: &mut App,
    ) {
        tasks.update(cx, |tasks, cx| {
            tasks.change_view_state(|state| change(&mut state.display), window, cx);
        });
    }

    fn render_layouts(&self, shown: TaskLayout, cx: &App) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let layouts = TaskLayout::ALL.iter().map(|layout| {
            let (layout, tasks) = (*layout, self.tasks.clone());
            let icon = match layout {
                TaskLayout::List => IconName::LeftToRightListBulletIcon,
                TaskLayout::Board => IconName::KanbanIcon,
            };
            let is_shown = layout == shown;
            Pressable::new(layout.as_str())
                .selector(format!("tasks-layout-{layout}"))
                .h(px(TOGGLE_HEIGHT))
                .px(px(8.))
                .gap(px(4.))
                .rounded(theme.radius.sm)
                .font_weight(FontWeight::MEDIUM)
                .text_size(theme.scale.text.xs)
                .text_color(match is_shown {
                    true => colors.text_primary,
                    false => colors.text_secondary,
                })
                .map(|item| match is_shown {
                    true => item.bg(colors.bg_active),
                    false => item.hover_fill(colors.bg_hover),
                })
                .child(Icon::new(icon).size(theme.scale.icon.sm))
                .toggled(is_shown)
                .text(translate(
                    &format!("tasks.display.layouts.{layout}"),
                    None,
                    &[],
                ))
                .on_click(move |_, window, cx| {
                    Self::change(&tasks, |display| display.layout = layout, window, cx);
                })
        });
        div()
            .flex()
            .gap(px(2.))
            .p(px(2.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(fade(colors.border_default, 72.))
            .children(layouts.collect::<Vec<_>>())
    }

    fn render_group(&self, display: TaskDisplay, cx: &App) -> impl IntoElement + use<> {
        let tasks = self.tasks.clone();
        let options = TaskGroupBy::ALL.iter().map(|group| {
            let label = translate(&format!("tasks.display.groups.{group}"), None, &[]);
            SelectOption::new(*group, label)
        });
        let select = outlined_select(
            "group-by",
            display.group_by,
            options.collect(),
            cx,
            move |group, window, cx| {
                Self::change(&tasks, |display| display.group_by = group, window, cx);
            },
        );
        option_row(
            IconName::LayerIcon,
            t!("tasks.display.groupBy"),
            select.w(px(CONTROL_WIDTH)),
            cx,
        )
    }

    fn render_order(&self, display: TaskDisplay, cx: &App) -> impl IntoElement + use<> {
        let tasks = self.tasks.clone();
        let options = TaskOrderBy::ALL.iter().map(|order| {
            let label = translate(&format!("tasks.display.orders.{order}"), None, &[]);
            SelectOption::new(*order, label)
        });
        let select = outlined_select(
            "order-by",
            display.order_by,
            options.collect(),
            cx,
            move |order, window, cx| {
                Self::change(&tasks, |display| display.order_by = order, window, cx);
            },
        );
        option_row(
            IconName::ArrowUpDownIcon,
            t!("tasks.display.orderBy"),
            select.w(px(CONTROL_WIDTH)),
            cx,
        )
    }

    fn render_switch(
        &self,
        icon: IconName,
        label: SharedString,
        is_on: bool,
        set: fn(&mut TaskDisplay, bool),
        cx: &App,
    ) -> impl IntoElement + use<> {
        let tasks = self.tasks.clone();
        let switch = Switch::new(label.clone(), is_on, move |is_on, window, cx| {
            Self::change(&tasks, |display| set(display, is_on), window, cx);
        });
        option_row(icon, label, switch.small(), cx)
    }
}

impl Render for DisplayPanel {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let display = self.tasks.read(cx).view_state().display;
        let is_list = display.layout == TaskLayout::List;
        let subtasks = is_list.then(|| {
            self.render_switch(
                IconName::LeftToRightListBulletIcon,
                t!("tasks.display.showSubtasks"),
                display.show_subtasks,
                |display, is_on| display.show_subtasks = is_on,
                cx,
            )
        });
        let done = is_list.then(|| {
            self.render_switch(
                IconName::CheckmarkCircle02Icon,
                t!("tasks.display.includeDone"),
                display.include_done,
                |display, is_on| display.include_done = is_on,
                cx,
            )
        });
        FloatingSurface::new()
            .w(px(PANEL_WIDTH))
            .pt(px(6.))
            .px(px(6.))
            .pb(px(12.))
            .text_size(cx.theme().scale.text.sm)
            .child(option_row(
                IconName::LayoutTwoColumnIcon,
                t!("tasks.display.layout"),
                self.render_layouts(display.layout, cx),
                cx,
            ))
            .children(is_list.then(|| self.render_group(display, cx)))
            .child(self.render_order(display, cx))
            .children(subtasks)
            .children(done)
    }
}

impl TasksPane {
    pub(super) fn render_display(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let trigger = tool_button("tasks-display", cx)
            .selector("tasks-display")
            .child(Icon::new(IconName::SlidersVerticalIcon).size(cx.theme().scale.icon.sm))
            .text(t!("tasks.display.label"));
        let tasks = self.tasks().clone();
        popover("tasks-display-popover")
            .anchor(Anchor::TopRight)
            .offset(px(8.))
            .trigger(trigger)
            .content(move |_, window, cx| {
                window.use_keyed_state("tasks-display-panel", cx, move |_, cx| {
                    cx.observe(&tasks, |_, _, cx| cx.notify()).detach();
                    DisplayPanel { tasks }
                })
            })
    }
}

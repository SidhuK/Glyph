use glyph_core::api::TaskView;
use gpui::{
    Context, FontWeight, IntoElement, KeyDownEvent, Role, SharedString, Window, div, prelude::*, px,
};

use super::TasksPane;
use crate::{
    assets::IconName,
    i18n::translate,
    t,
    tasks::{state::slot, widgets::full_date},
    theme::{ActiveTheme as _, color::fade},
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _, Pressable},
};

const VIEWS: [(TaskView, &str); 4] = [
    (TaskView::Today, "today"),
    (TaskView::Upcoming, "upcoming"),
    (TaskView::All, "all"),
    (TaskView::Done, "done"),
];
const TAB_HEIGHT: f32 = 22.;
const TOP: f32 = 78.;
const GAP: f32 = 16.;

impl TasksPane {
    pub fn show_view(&mut self, view: TaskView, window: &mut Window, cx: &mut Context<Self>) {
        self.pending_filter = None;
        self.returns_to = None;
        self.tasks
            .update(cx, |tasks, cx| tasks.show_view(view, window, cx));
        self.scroll_to_top();
        cx.notify();
    }

    fn step_view(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let shown = slot(self.tasks.read(cx).view());
        let last = VIEWS.len() - 1;
        let next = match event.keystroke.key.as_str() {
            "right" => (shown + 1) % VIEWS.len(),
            "left" => (shown + last) % VIEWS.len(),
            "home" => 0,
            "end" => last,
            _ => return,
        };
        cx.stop_propagation();
        self.show_view(VIEWS[next].0, window, cx);
        self.tab_focus[next].focus(window, cx);
    }

    fn render_tabs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shown = self.tasks.read(cx).view();
        let tabs = VIEWS.iter().enumerate().map(|(index, (view, id))| {
            let view = *view;
            let theme = cx.theme();
            let colors = theme.colors;
            let is_shown = view == shown;
            let ink = match is_shown {
                true => colors.text_primary,
                false => colors.text_secondary,
            };
            let selector = format!("tasks-{id}");
            div()
                .id(SharedString::from(*id))
                .debug_selector(move || selector)
                .named(
                    Role::Tab,
                    translate(&format!("tasks.views.{id}.tab"), None, &[]),
                )
                .aria_selected(is_shown)
                .track_focus(&self.tab_focus[index])
                .tab_index(match is_shown {
                    true => 0,
                    false => -1,
                })
                .inner_focus_ring(cx)
                .flex()
                .h(px(TAB_HEIGHT))
                .items_center()
                .px(px(10.))
                .rounded(theme.radius.sm)
                .text_size(theme.scale.text.xs)
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink)
                .when(is_shown, |tab| tab.bg(colors.bg_active))
                .when(!is_shown, |tab| {
                    tab.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.sm))
                        .hover(move |style| style.text_color(colors.text_primary))
                })
                .child(translate(&format!("tasks.views.{id}.tab"), None, &[]))
                .on_click(cx.listener(move |pane, _, window, cx| pane.show_view(view, window, cx)))
        });
        let tabs: Vec<_> = tabs.collect();
        let theme = cx.theme();
        div()
            .id("tasks-views")
            .flex()
            .gap(px(2.))
            .p(px(2.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(fade(theme.colors.border_default, 72.))
            .on_key_down(cx.listener(Self::step_view))
            .children(tabs)
    }

    fn render_new_task(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let is_open = self.tasks.read(cx).quick_add().is_some();
        let pane = cx.entity();
        let theme = cx.theme();
        let colors = theme.colors;
        Pressable::new("new-task")
            .selector("new-task")
            .disabled(is_open)
            .h(px(26.))
            .px(px(8.))
            .border_1()
            .border_color(fade(colors.border_default, 72.))
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_primary)
            .hover_fill(colors.bg_hover)
            .child(Icon::new(IconName::PlusSignIcon).size(theme.scale.icon.sm))
            .text(t!("tasks.newTask"))
            .on_click(move |_, _, cx| {
                pane.update(cx, |pane, cx| {
                    pane.scroll_to_top();
                    pane.tasks.update(cx, |tasks, cx| tasks.open_new_task(cx));
                });
            })
    }

    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let tasks = self.tasks.read(cx);
        let (view, today) = (tasks.view(), tasks.today());
        let (_, id) = VIEWS[slot(view)];
        let subtitle = (view == TaskView::Today).then(|| SharedString::from(full_date(today, cx)));
        let tabs = self.render_tabs(cx);
        let new_task = self.render_new_task(cx);
        let theme = cx.theme();
        let (text, colors) = (theme.scale.text, theme.colors);
        div()
            .flex()
            .flex_wrap()
            .items_end()
            .justify_between()
            .gap(px(12.))
            .pt(px(TOP))
            .pb(px(GAP))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .min_w_0()
                    .gap(px(2.))
                    .child(
                        div()
                            .text_size(text.xl)
                            .line_height(theme.scale.leading(text.xl, 1.2))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(colors.text_primary)
                            .child(translate(&format!("tasks.views.{id}.title"), None, &[])),
                    )
                    .child(
                        div()
                            .text_size(text.sm)
                            .min_h(px(22.))
                            .text_color(colors.text_tertiary)
                            .children(subtitle),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(tabs)
                    .child(new_task),
            )
    }
}

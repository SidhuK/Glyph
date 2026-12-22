use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, div, prelude::*, px, relative,
};

use super::{
    panel::InfoPanel,
    parts::{COLUMN_GAP, label_column, section_label},
    text::{file_size, grouped},
};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, Theme},
    ui::{Hinted as _, Icon, TaskProgress},
};

const NOTHING: &str = "—";

fn number(value: String, label: SharedString, theme: &Theme) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_col()
        .gap(px(2.))
        .min_w_0()
        .child(
            div()
                .truncate()
                .text_size(theme.scale.text.sm)
                .font_weight(FontWeight::SEMIBOLD)
                .line_height(relative(1.3))
                .text_color(theme.colors.text_primary)
                .child(value),
        )
        .child(
            div()
                .truncate()
                .text_size(theme.scale.text.xs2)
                .line_height(relative(1.2))
                .text_color(theme.colors.text_tertiary)
                .child(label),
        )
}

fn file_row(
    id: &'static str,
    icon: IconName,
    label: SharedString,
    value: String,
    theme: &Theme,
) -> impl IntoElement + use<> {
    let shown = div()
        .id(id)
        .flex_1()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_color(theme.colors.text_secondary);
    let shown = match icon {
        IconName::Folder01Icon => shown.text_ellipsis_start(),
        _ => shown.text_ellipsis(),
    };
    div()
        .flex()
        .items_center()
        .gap(COLUMN_GAP)
        .min_h(theme.scale.text.base * (30. / 14.))
        .text_size(theme.scale.text.base * (12.5 / 14.))
        .line_height(relative(1.3))
        .text_color(theme.colors.text_tertiary)
        .child(
            div()
                .flex()
                .flex_none()
                .items_center()
                .gap(px(8.))
                .w(label_column(theme))
                .overflow_hidden()
                .whitespace_nowrap()
                .child(
                    div()
                        .flex()
                        .flex_none()
                        .w(px(18.))
                        .justify_center()
                        .child(Icon::new(icon).size(theme.scale.icon.sm)),
                )
                .child(label),
        )
        .child(shown.child(value.clone()).hinted(value))
}

impl InfoPanel {
    fn tasks_card(&self, theme: &Theme) -> Option<AnyElement> {
        let tasks = self.facts.tasks;
        if tasks.total == 0 {
            return None;
        }
        let done = t!(
            "editor:infoSidebar.stats.tasksDone",
            completed = grouped(tasks.completed as usize),
            total = grouped(tasks.total as usize)
        );
        let card = div()
            .flex()
            .items_center()
            .gap(px(8.))
            .mt(px(10.))
            .mx(px(-8.))
            .p(px(8.))
            .rounded(theme.radius.md)
            .bg(theme.colors.bg_tertiary)
            .text_size(theme.scale.text.sm)
            .line_height(relative(1.3))
            .text_color(theme.colors.text_secondary)
            .child(
                div()
                    .flex()
                    .w(px(18.))
                    .justify_center()
                    .child(TaskProgress::new(tasks.completed, tasks.total)),
            )
            .child(t!("editor:infoSidebar.stats.tasks"))
            .child(
                div()
                    .ml_auto()
                    .font_weight(FontWeight::MEDIUM)
                    .text_color(theme.colors.text_primary)
                    .child(done),
            );
        Some(card.into_any_element())
    }

    pub(super) fn stats_tab(&self, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme().clone();
        let stats = self.facts.stats;
        let row = |left: AnyElement, right: AnyElement| {
            div()
                .flex()
                .gap(COLUMN_GAP)
                .child(div().flex_none().w(label_column(&theme)).child(left))
                .child(div().flex_1().min_w_0().child(right))
        };
        let cell = |value: String, label: SharedString| {
            number(value, label, &theme).into_any_element()
        };
        let numbers = div()
            .flex()
            .flex_col()
            .gap(px(12.))
            .pt(px(6.))
            .pb(px(4.))
            .child(row(
                cell(
                    grouped(stats.words),
                    t!("editor:infoSidebar.stats.words"),
                ),
                cell(
                    grouped(stats.characters),
                    t!("editor:infoSidebar.stats.characters"),
                ),
            ))
            .child(row(
                cell(
                    grouped(stats.lines),
                    t!("editor:infoSidebar.stats.lines"),
                ),
                cell(
                    stats.reading_time(),
                    t!("editor:infoSidebar.stats.readingTime"),
                ),
            ));
        let when = |date: &Option<String>| date.clone().unwrap_or_else(|| NOTHING.to_owned());
        let files = [
            (
                "file-modified",
                IconName::Clock01Icon,
                t!("editor:infoSidebar.stats.fileModified"),
                when(&self.dates.modified),
            ),
            (
                "file-created",
                IconName::CalendarAdd01Icon,
                t!("editor:infoSidebar.stats.fileCreated"),
                when(&self.dates.created),
            ),
            (
                "file-path",
                IconName::Folder01Icon,
                t!("editor:infoSidebar.stats.path"),
                self.path(cx).to_string(),
            ),
            (
                "file-size",
                IconName::File01Icon,
                t!("editor:infoSidebar.stats.size"),
                file_size(self.facts.bytes),
            ),
        ];
        let rows = files
            .into_iter()
            .map(|(id, icon, label, value)| file_row(id, icon, label, value, &theme));
        div()
            .flex()
            .flex_col()
            .child(
                div()
                    .pt(px(8.))
                    .pb(px(10.))
                    .child(numbers)
                    .children(self.tasks_card(&theme)),
            )
            .child(
                div()
                    .mt(px(2.))
                    .pt(px(12.) - (theme.scale.text.base * 2. - theme.scale.text.xs2) / 2.)
                    .pb(px(10.))
                    .border_t_1()
                    .border_color(theme.colors.border_light)
                    .child(
                        section_label(&theme)
                            .mb(px(4.))
                            .child(t!("editor:infoSidebar.stats.file")),
                    )
                    .children(rows),
            )
            .into_any_element()
    }
}

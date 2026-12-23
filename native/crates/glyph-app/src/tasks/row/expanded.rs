use std::sync::Arc;

use glyph_core::{
    api::{TaskFieldEdits, TaskRecord},
    dates::{iso_date, parse_iso_date},
    tasks::{priority::PriorityLevel, title::note_path_label},
};
use gpui::{App, Entity, FontWeight, Hsla, IntoElement, SharedString, Window, div, prelude::*, px};

use super::subtasks::render_subtasks;
use crate::{
    assets::IconName,
    t,
    tasks::{
        state::Tasks,
        widgets::{
            TaskGlyph, date_popover, due_label, due_tone, priority_glyph, priority_label,
            priority_menu, status_label, status_menu, tag_panel,
        },
    },
    theme::{ActiveTheme as _, color::fade},
    ui::{DropdownMenu, Icon, Pressable, popover},
};

const PROPERTY_HEIGHT: f32 = 24.;
const LEFT: f32 = 52.;

fn property(id: &'static str, ink: Option<Hsla>, cx: &App) -> Pressable {
    let theme = cx.theme();
    let colors = theme.colors;
    Pressable::new(id)
        .h(px(PROPERTY_HEIGHT))
        .px(px(8.))
        .border_1()
        .border_color(fade(colors.border_default, 72.))
        .bg(colors.bg_primary)
        .text_size(theme.scale.text.xs)
        .text_color(ink.unwrap_or(colors.text_primary))
        .hover_fill(colors.bg_hover)
}

fn small_icon(icon: IconName, cx: &App) -> Icon {
    Icon::new(icon).size(cx.theme().scale.icon.sm)
}

fn status_button(tasks: &Entity<Tasks>, record: &Arc<TaskRecord>, cx: &App) -> impl IntoElement {
    let trigger = property("status", None, cx)
        .child(TaskGlyph::new(record.status_kind).size(14.))
        .label(t!(
            "tasks.properties.statusLabel",
            value = status_label(record.status_kind)
        ))
        .child(status_label(record.status_kind));
    let (tasks, record) = (tasks.clone(), record.clone());
    DropdownMenu::new("status-menu", trigger, move |_, _| {
        let (tasks, record) = (tasks.clone(), record.clone());
        status_menu(record.status_kind, move |status, window, cx| {
            tasks.update(cx, |tasks, cx| {
                tasks.set_status(&record, status, window, cx);
            });
        })
    })
}

fn date_button(tasks: &Entity<Tasks>, record: &Arc<TaskRecord>, cx: &App) -> impl IntoElement {
    let today = tasks.read(cx).today();
    let theme = cx.theme();
    let (label, ink) = match &record.due {
        Some(due) => (due_label(due, today, cx), due_tone(due, today, theme)),
        None => (t!("tasks.properties.due"), theme.colors.text_tertiary),
    };
    let trigger = property("due", Some(ink), cx)
        .label(t!("tasks.properties.dueLabel", value = label.clone()))
        .child(small_icon(IconName::Calendar03Icon, cx))
        .child(label);
    let value = record.due.as_deref().and_then(parse_iso_date);
    let (tasks, record) = (tasks.clone(), record.clone());
    date_popover("due-popover", trigger, value, move |date, window, cx| {
        let due = date.map(iso_date);
        if due != record.due {
            let fields = TaskFieldEdits {
                due: Some(due),
                ..Default::default()
            };
            tasks.update(cx, |tasks, cx| {
                tasks.set_fields(std::slice::from_ref(&record), &fields, window, cx);
            });
        }
    })
}

fn priority_button(tasks: &Entity<Tasks>, record: &Arc<TaskRecord>, cx: &App) -> impl IntoElement {
    let level = PriorityLevel::of(record.priority);
    let (label, ink) = match level {
        PriorityLevel::None => (
            t!("tasks.properties.priority"),
            Some(cx.theme().colors.text_tertiary),
        ),
        _ => (priority_label(record.priority), None),
    };
    let trigger = property("priority", ink, cx)
        .label(t!("tasks.properties.priorityLabel", value = label.clone()))
        .child(priority_glyph(record.priority, cx))
        .child(label);
    let (tasks, record) = (tasks.clone(), record.clone());
    DropdownMenu::new("priority-menu", trigger, move |_, _| {
        let (tasks, record) = (tasks.clone(), record.clone());
        priority_menu(record.priority, move |priority, window, cx| {
            if PriorityLevel::of(priority) != level {
                let fields = TaskFieldEdits {
                    priority: Some(priority),
                    ..Default::default()
                };
                tasks.update(cx, |tasks, cx| {
                    tasks.set_fields(std::slice::from_ref(&record), &fields, window, cx);
                });
            }
        })
    })
}

fn tag_button(tasks: &Entity<Tasks>, record: &Arc<TaskRecord>, cx: &App) -> impl IntoElement {
    let trigger = property("tag", Some(cx.theme().colors.text_tertiary), cx)
        .child(small_icon(IconName::Tag01Icon, cx))
        .text(t!("tasks.properties.tag"));
    let (tasks, record) = (tasks.clone(), record.clone());
    popover("tag-popover")
        .offset(px(6.))
        .trigger(trigger)
        .content(move |_, window, cx| {
            let (tasks, record) = (tasks.clone(), record.clone());
            let taken = record.tags.clone();
            let tags = tasks.read(cx).context().tags.clone();
            let add = move |tag: &str, window: &mut Window, cx: &mut App| {
                let title = format!("{} #{tag}", record.title.trim_end());
                tasks.update(cx, |tasks, cx| {
                    drop(tasks.set_title(&record, title, window, cx));
                });
            };
            tag_panel(&tags, taken, add, window, cx)
        })
}

fn breadcrumb(record: &TaskRecord, cx: &App) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let separator = theme.colors.text_quaternary;
    let place = note_path_label(&record.note_path).to_owned();
    let heading = record.heading.clone().filter(|heading| !heading.is_empty());
    let label = |text: String| div().min_w_0().truncate().child(SharedString::from(text));
    div()
        .flex()
        .min_w_0()
        .items_center()
        .gap(px(6.))
        .child(Icon::new(IconName::File01Icon).size(theme.scale.icon.xs))
        .child(label(place))
        .children(heading.map(|heading| {
            div()
                .flex()
                .min_w_0()
                .gap(px(6.))
                .child(div().text_color(separator).child("›"))
                .child(label(heading))
        }))
}

pub fn render_expanded(
    tasks: &Entity<Tasks>,
    record: &Arc<TaskRecord>,
    is_card: bool,
    cx: &App,
) -> impl IntoElement + use<> {
    let theme = cx.theme();
    let colors = theme.colors;
    let (opened, target) = (tasks.clone(), record.clone());
    let open = Pressable::new("open-in-note")
        .selector("open-in-note")
        .h(px(24.))
        .px(px(6.))
        .gap(px(4.))
        .rounded(theme.radius.sm)
        .text_color(colors.text_secondary)
        .font_weight(FontWeight::NORMAL)
        .hover_fill(colors.bg_hover)
        .hover_ink(colors.text_primary)
        .text(t!("tasks.openInNote"))
        .child(Icon::new(IconName::ArrowUpRight01Icon).size(theme.scale.icon.xs))
        .on_click(move |_, _, cx| opened.update(cx, |tasks, cx| tasks.open_in_note(&target, cx)));
    div()
        .flex()
        .flex_col()
        .gap(px(8.))
        .when(!is_card, |panel| {
            panel.pt(px(2.)).pr(px(6.)).pb(px(8.)).pl(px(LEFT))
        })
        .child(
            div()
                .flex()
                .flex_wrap()
                .gap(px(4.))
                .child(status_button(tasks, record, cx))
                .child(date_button(tasks, record, cx))
                .child(priority_button(tasks, record, cx))
                .child(tag_button(tasks, record, cx)),
        )
        .children(render_subtasks(tasks, record, cx))
        .child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .gap(px(12.))
                .text_size(theme.scale.text.xs)
                .text_color(colors.text_tertiary)
                .child(breadcrumb(record, cx))
                .child(open),
        )
}

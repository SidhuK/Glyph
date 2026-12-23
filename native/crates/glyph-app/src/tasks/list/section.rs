use glyph_core::{
    api::{TaskFieldEdits, TaskRecord},
    dates::{
        iso_date,
        localized::{DateStyle, format_localized},
    },
    tasks::views::{SectionLabel, TaskSection},
};
use std::sync::Arc;

use chrono::{Days, NaiveDate};
use gpui::{
    Anchor, AnyElement, App, Context, FontWeight, IntoElement, SharedString, div, prelude::*, px,
};

use crate::{
    assets::IconName,
    i18n::{app_language, translate},
    t,
    tasks::{
        pane::TasksPane,
        widgets::{
            TaskGlyph, compact_date, date_popover, priority_glyph, priority_label, status_label,
        },
    },
    theme::ActiveTheme as _,
    ui::{Icon, Pressable, tabular},
};

const HEIGHT: f32 = 36.;
const ACTION_HEIGHT: f32 = 40.;
const GLYPH: f32 = 14.;

struct Heading {
    label: SharedString,
    detail: Option<SharedString>,
    icon: Option<AnyElement>,
}

impl Heading {
    fn plain(label: SharedString) -> Self {
        Self {
            label,
            detail: None,
            icon: None,
        }
    }

    fn with_icon(label: SharedString, icon: AnyElement) -> Self {
        Self {
            label,
            detail: None,
            icon: Some(icon),
        }
    }
}

fn day_heading(day: NaiveDate, today: NaiveDate, cx: &App) -> Heading {
    let label = match day {
        _ if day == today => t!("tasks.date.today"),
        _ if day == today + Days::new(1) => t!("tasks.date.tomorrow"),
        _ => format_localized(day, app_language(), DateStyle::LongWeekday).into(),
    };
    Heading {
        label,
        detail: Some(compact_date(day, today, cx).into()),
        icon: None,
    }
}

fn heading_of(label: &SectionLabel, today: NaiveDate, cx: &App) -> Heading {
    let icon = |icon: IconName| {
        let size = cx.theme().scale.icon.sm;
        Icon::new(icon).size(size).into_any_element()
    };
    match label {
        SectionLabel::Overdue => Heading::plain(t!("tasks.sections.overdue")),
        SectionLabel::Today => Heading::plain(t!("tasks.sections.today")),
        SectionLabel::Day(day) => day_heading(*day, today, cx),
        SectionLabel::Month(month) => Heading::plain(
            format_localized(*month, app_language(), DateStyle::LongMonthYear).into(),
        ),
        SectionLabel::Done(bucket) => {
            let key = format!("tasks.doneSections.{bucket}");
            Heading::plain(translate(&key, None, &[]))
        }
        SectionLabel::Note { title, folder } => Heading {
            label: title.clone().into(),
            detail: (!folder.is_empty()).then(|| folder.clone().into()),
            icon: Some(icon(IconName::File01Icon)),
        },
        SectionLabel::Status(status) => {
            let glyph = TaskGlyph::new(*status).size(GLYPH).into_any_element();
            Heading::with_icon(status_label(*status), glyph)
        }
        SectionLabel::Due(bucket) => {
            let key = format!("tasks.dueGroups.{bucket}");
            Heading::with_icon(translate(&key, None, &[]), icon(IconName::Calendar03Icon))
        }
        SectionLabel::Priority(priority) => {
            let glyph = priority_glyph(*priority, cx).into_any_element();
            Heading::with_icon(priority_label(*priority), glyph)
        }
        SectionLabel::Tag(tag) => {
            Heading::with_icon(format!("#{tag}").into(), icon(IconName::HashtagIcon))
        }
        SectionLabel::NoTags => Heading::with_icon(t!("tasks.noTags"), icon(IconName::HashtagIcon)),
    }
}

pub fn section_height(section: &TaskSection, is_first: bool) -> f32 {
    match section.reschedule.is_empty() || is_first {
        true => HEIGHT,
        false => ACTION_HEIGHT,
    }
}

impl TasksPane {
    fn render_reschedule(
        &self,
        records: &[Arc<TaskRecord>],
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let trigger = Pressable::new("reschedule")
            .selector("reschedule")
            .h(px(26.))
            .px(px(8.))
            .text_size(theme.scale.text.sm)
            .text_color(theme.colors.text_secondary)
            .hover_fill(theme.colors.bg_hover)
            .hover_ink(theme.colors.text_primary)
            .label(t!("tasks.rescheduleLabel", count = records.len() as i64))
            .child(t!("tasks.reschedule"));
        let (tasks, records) = (self.tasks().clone(), records.to_vec());
        date_popover(
            "reschedule-popover",
            trigger,
            None,
            move |due, window, cx| {
                let fields = TaskFieldEdits {
                    due: Some(due.map(iso_date)),
                    ..Default::default()
                };
                tasks.update(cx, |tasks, cx| {
                    tasks.set_fields(&records, &fields, window, cx)
                });
            },
        )
        .anchor(Anchor::TopRight)
    }

    pub(super) fn render_section(
        &self,
        section: &TaskSection,
        is_first: bool,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let today = self.tasks().read(cx).today();
        let heading = heading_of(&section.label, today, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let quiet = |text: SharedString| {
            div()
                .flex_none()
                .text_color(colors.text_tertiary)
                .font_weight(FontWeight::NORMAL)
                .child(text)
        };
        let is_overdue = section.label == SectionLabel::Overdue;
        let reschedule = (!section.reschedule.is_empty())
            .then(|| self.render_reschedule(&section.reschedule, cx));
        div()
            .id(SharedString::from(section.id.clone()))
            .flex()
            .h(px(section_height(section, is_first)))
            .items_center()
            .justify_between()
            .gap(px(8.))
            .px(px(6.))
            .pb(px(4.))
            .pt(px(if is_first { 2. } else { 10. }))
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(8.))
                    .text_size(theme.scale.text.sm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(colors.text_primary)
                    .children(heading.icon.map(|icon| {
                        div()
                            .flex_none()
                            .text_color(colors.text_tertiary)
                            .child(icon)
                    }))
                    .child(
                        div()
                            .min_w_0()
                            .truncate()
                            .when(is_overdue, |label| label.text_color(colors.palette_red))
                            .child(heading.label),
                    )
                    .children(heading.detail.map(quiet))
                    .children(
                        section
                            .count
                            .map(|count| quiet(count.to_string().into()).font_features(tabular())),
                    ),
            )
            .children(reschedule)
    }
}

use glyph_core::{api::GitHistoryCommit, dates::DateDisplayFormat};
use gpui::{
    AnyElement, App, Context, Div, Entity, FontWeight, Hsla, IntoElement, Render, SharedString,
    Stateful, Subscription, Window, div, prelude::*, px, relative,
};

use super::{
    NoteHistory,
    dates::SavedAt,
    parts::{change_stats, subject},
};
use crate::{
    app::settings,
    editor::info::quiet_line,
    t,
    theme::{
        ActiveTheme as _, Theme,
        color::{fade, mix},
    },
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _},
};

const AUTO_SYNC_SUBJECT: &str = "Glyph sync";
const TEXT_LEFT: f32 = 28.;

pub struct HistoryTimeline {
    history: Entity<NoteHistory>,
    synced_at: Option<i64>,
    _subscriptions: [Subscription; 2],
}

fn synced_at(history: &Entity<NoteHistory>, cx: &App) -> Option<i64> {
    let git = history.read(cx).context.git.read(cx);
    git.status().and_then(|status| status.last_success_at_ms)
}

fn row(id: SharedString, is_pressed: bool, theme: &Theme, cx: &App) -> Stateful<Div> {
    let colors = theme.colors;
    let hover = fade(colors.bg_hover, 68.);
    div()
        .id(id.clone())
        .debug_selector(move || id.to_string())
        .relative()
        .w_full()
        .py(px(6.))
        .pr(px(8.))
        .pl(px(TEXT_LEFT))
        .rounded(theme.radius.md)
        .cursor_pointer()
        .tab_index(0)
        .inner_focus_ring(cx)
        .when(is_pressed, |row| {
            row.bg(mix(colors.accent_color, 7., colors.bg_hover))
        })
        .when(!is_pressed, |row| {
            row.hover_fill(HoverFill::new(hover, theme.radius.md))
        })
}

fn title(text: SharedString, is_quiet: bool, theme: &Theme) -> Div {
    div()
        .line_clamp(2)
        .text_ellipsis()
        .text_size(theme.scale.text.sm)
        .line_height(relative(1.3))
        .map(|title| match is_quiet {
            true => title.text_color(theme.colors.text_secondary),
            false => title
                .font_weight(FontWeight::MEDIUM)
                .text_color(theme.colors.text_primary),
        })
        .child(text)
}

fn meta(theme: &Theme) -> Div {
    div()
        .flex()
        .gap(px(8.))
        .mt(px(2.))
        .text_size(theme.scale.text.xs)
        .line_height(relative(1.3))
        .text_color(theme.colors.text_tertiary)
}

fn dot(color: Hsla) -> Div {
    div()
        .absolute()
        .left(px(11.))
        .top(px(12.))
        .size(px(5.))
        .rounded_full()
        .bg(color)
}

fn rail(theme: &Theme) -> Div {
    div()
        .absolute()
        .left(px(13.))
        .top(px(16.))
        .bottom(px(14.))
        .w(px(1.))
        .bg(theme.colors.border_default)
}

fn day_heading(day: String, theme: &Theme) -> Div {
    div()
        .pt(px(12.))
        .pr(px(8.))
        .pb(px(4.))
        .pl(px(TEXT_LEFT))
        .text_size(theme.scale.text.xs2)
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(relative(1.2))
        .text_color(theme.colors.text_secondary)
        .child(day)
}

impl HistoryTimeline {
    pub fn new(history: Entity<NoteHistory>, cx: &mut Context<Self>) -> Self {
        let git = history.read(cx).context.git.clone();
        let subscriptions = [
            cx.observe(&history, |_, history, cx| {
                history.update(cx, |history, cx| history.load_if_missing(cx));
                cx.notify();
            }),
            cx.observe(&git, |timeline, _, cx| timeline.git_changed(cx)),
        ];
        history.update(cx, |history, cx| history.load(cx));
        Self {
            synced_at: synced_at(&history, cx),
            history,
            _subscriptions: subscriptions,
        }
    }

    fn git_changed(&mut self, cx: &mut Context<Self>) {
        let synced_at = synced_at(&self.history, cx);
        if synced_at != self.synced_at {
            self.synced_at = synced_at;
            self.history.update(cx, |history, cx| history.load(cx));
        }
        cx.notify();
    }

    fn current_note(&self, theme: &Theme, cx: &mut Context<Self>) -> AnyElement {
        let history = self.history.read(cx);
        let restored = history.restored_commit();
        let restored = restored.and_then(|commit| SavedAt::of(commit.timestamp_ms));
        let synced = self.synced_at.and_then(SavedAt::of);
        let state = match (restored, synced) {
            (Some(restored), _) => Some(t!(
                "editor:infoSidebar.history.restoredFrom",
                when = restored.day_and_time()
            )),
            (None, Some(synced)) => Some(t!(
                "editor:infoSidebar.history.lastSynced",
                when = synced.relative()
            )),
            (None, None) => None,
        };
        let ring = dot(theme.colors.bg_primary)
            .left(px(10.))
            .top(px(11.))
            .size(px(7.))
            .border(px(1.5))
            .border_color(theme.colors.accent_color);
        row("version:current".into(), !history.is_open(), theme, cx)
            .child(ring)
            .child(title(
                t!("editor:infoSidebar.history.currentNote"),
                false,
                theme,
            ))
            .children(state.map(|state| meta(theme).child(state)))
            .on_click(cx.listener(|timeline, _, _, cx| {
                timeline.history.update(cx, |history, cx| history.close(cx));
            }))
            .into_any_element()
    }

    fn version(
        &self,
        commit: &GitHistoryCommit,
        saved: Option<&SavedAt>,
        format: DateDisplayFormat,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let history = self.history.read(cx);
        let is_pressed = history.is_opened(commit);
        let is_opening = history.opening.as_ref() == Some(&commit.hash);
        let colors = theme.colors;
        let color = match is_pressed {
            true => colors.accent_color,
            false => mix(colors.text_primary, 45., colors.bg_primary),
        };
        let time = match is_opening {
            true => t!("editor:infoSidebar.history.opening"),
            false => saved.map(SavedAt::time).unwrap_or_default().into(),
        };
        let opened = commit.clone();
        row(
            format!("version:{}", commit.hash).into(),
            is_pressed,
            theme,
            cx,
        )
        .child(dot(color))
        .child(title(
            subject(commit),
            commit.subject == AUTO_SYNC_SUBJECT,
            theme,
        ))
        .child(
            meta(theme)
                .child(time)
                .children(change_stats(commit, theme)),
        )
        .when_some(saved, |row, saved| row.hinted(saved.full(format)))
        .on_click(cx.listener(move |timeline, _, _, cx| {
            let commit = opened.clone();
            timeline
                .history
                .update(cx, |history, cx| history.open(commit, cx));
        }))
        .into_any_element()
    }
}

impl Render for HistoryTimeline {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme().clone();
        let format = settings(cx).ui.date_display_format;
        let history = self.history.read(cx);
        let versions = history.versions.clone();
        let error = history.load_error.clone().or(history.open_error.clone());
        let is_empty = versions
            .as_ref()
            .is_some_and(|versions| versions.is_empty());
        let note = match (&error, &versions) {
            (None, None) => Some(t!("editor:infoSidebar.history.loading")),
            (None, Some(_)) if is_empty => Some(t!("editor:infoSidebar.history.empty")),
            _ => None,
        };
        let mut rows = vec![self.current_note(&theme, cx)];
        let mut last_day = None;
        for commit in versions.iter().flat_map(|versions| versions.iter()) {
            let saved = SavedAt::of(commit.timestamp_ms);
            let day = saved.as_ref().map(SavedAt::day);
            if day != last_day {
                rows.extend(
                    day.clone()
                        .map(|day| day_heading(day, &theme).into_any_element()),
                );
                last_day = day;
            }
            rows.push(self.version(commit, saved.as_ref(), format, &theme, cx));
        }
        div()
            .pt(px(8.))
            .children(error.map(|error| quiet_line(error, &theme)))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .child(rail(&theme))
                    .children(rows),
            )
            .children(note.map(|note| quiet_line(note, &theme)))
    }
}

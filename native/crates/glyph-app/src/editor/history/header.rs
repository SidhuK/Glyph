use glyph_core::api::GitHistoryCommit;
use gpui::{
    AnyElement, App, Context, Div, FontWeight, IntoElement, Pixels, SharedString, Window, div,
    prelude::*, px, relative,
};

use super::{
    dates::SavedAt,
    parts::{change_stats, subject},
    version::{VersionMode, VersionView},
};
use crate::{
    app::settings,
    assets::IconName,
    t,
    theme::{ActiveTheme as _, Theme, color::fade},
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, IconButton},
};

const BUSY_OPACITY: f32 = 0.6;

fn action(
    id: &'static str,
    label: SharedString,
    is_busy: bool,
    theme: &Theme,
    cx: &App,
    run: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    let colors = theme.colors;
    div()
        .id(id)
        .debug_selector(move || id.into())
        .flex()
        .items_center()
        .h(px(28.))
        .px(px(10.))
        .rounded(theme.radius.sm)
        .border_1()
        .border_color(colors.border_default)
        .text_size(theme.scale.text.xs)
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .inner_focus_ring(cx)
        .when(!is_busy, |button| {
            button.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.sm))
        })
        .child(label)
        .map(|button| match is_busy {
            true => button.opacity(BUSY_OPACITY),
            false => button.tab_index(0).cursor_pointer().on_click(run),
        })
}

impl VersionView {
    fn modes(&self, theme: &Theme, cx: &mut Context<Self>) -> Div {
        let colors = theme.colors;
        let modes = [
            (
                VersionMode::Changes,
                "version-changes",
                t!("editor:infoSidebar.history.changes"),
            ),
            (
                VersionMode::Note,
                "version-note",
                t!("editor:infoSidebar.history.thisVersion"),
            ),
        ];
        div()
            .flex()
            .gap(px(2.))
            .p(px(2.))
            .border_1()
            .border_color(fade(colors.border_default, 72.))
            .rounded(theme.radius.md)
            .children(modes.map(|(mode, id, label)| {
                let is_on = mode == self.mode;
                div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .flex()
                    .items_center()
                    .h(px(22.))
                    .px(px(8.))
                    .rounded(theme.radius.sm)
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .cursor_pointer()
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .map(|item| match is_on {
                        true => item.bg(colors.bg_active).text_color(colors.text_primary),
                        false => item
                            .text_color(colors.text_secondary)
                            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.sm)),
                    })
                    .child(label)
                    .on_click(cx.listener(move |view, _, window, cx| {
                        view.set_mode(mode, window, cx);
                    }))
            }))
    }

    fn restore_action(
        &self,
        commit: &GitHistoryCommit,
        theme: &Theme,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let history = self.history.read(cx);
        let is_busy = history.is_writing();
        let restored = history.restored_commit();
        if restored.is_none_or(|restored| restored.hash != commit.hash) {
            let commit = commit.clone();
            let label = t!("editor:infoSidebar.history.restore");
            let run = cx.listener(move |view, _, window, cx| {
                let commit = commit.clone();
                view.history
                    .update(cx, |history, cx| history.restore(commit, window, cx));
            });
            return action("restore-version", label, is_busy, theme, cx, run).into_any_element();
        }
        let label = t!("editor:infoSidebar.history.undo");
        let run = cx.listener(|view, _, window, cx| {
            view.history
                .update(cx, |history, cx| history.undo(window, cx));
        });
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .child(
                div()
                    .text_size(theme.scale.text.xs)
                    .text_color(theme.colors.text_secondary)
                    .whitespace_nowrap()
                    .child(t!("editor:infoSidebar.history.restored")),
            )
            .child(action("undo-restore", label, is_busy, theme, cx, run))
            .into_any_element()
    }

    pub(super) fn header(
        &self,
        commit: &GitHistoryCommit,
        gutter: Pixels,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let theme = cx.theme().clone();
        let text = theme.scale.text;
        let saved = SavedAt::of(commit.timestamp_ms);
        let format = settings(cx).ui.date_display_format;
        let title = div()
            .flex()
            .items_start()
            .gap(px(8.))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .pt(px(3.))
                    .text_size(text.base)
                    .font_weight(FontWeight::MEDIUM)
                    .line_height(relative(1.35))
                    .child(subject(commit)),
            )
            .child(
                IconButton::new("close-version", IconName::Cancel01Icon)
                    .icon_size(theme.scale.icon.lg)
                    .hint(t!("editor:infoSidebar.history.backToEditor"))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.history.update(cx, |history, cx| history.close(cx));
                    })),
            );
        let when = div()
            .id("version-when")
            .flex()
            .gap(px(8.))
            .text_size(text.xs)
            .line_height(relative(1.5))
            .text_color(theme.colors.text_tertiary)
            .whitespace_nowrap()
            .children(saved.as_ref().map(SavedAt::day_and_time))
            .children(change_stats(commit, &theme))
            .when_some(saved, |when, saved| when.hinted(saved.full(format)));
        let tools = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap(px(8.))
            .mt(px(8.))
            .child(self.modes(&theme, cx))
            .child(self.restore_action(commit, &theme, cx));
        div()
            .flex_none()
            .pt(px(10.))
            .pr(px(12.))
            .pb(px(10.))
            .pl(gutter)
            .border_b_1()
            .border_color(theme.colors.border_light)
            .child(title)
            .child(div().flex().mt(px(6.)).child(when))
            .child(tools)
            .into_any_element()
    }
}

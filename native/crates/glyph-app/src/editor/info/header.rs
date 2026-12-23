use gpui::{
    AppContext as _, Context, Div, FontWeight, IntoElement, SharedString, Stateful, div,
    prelude::*, px, relative,
};

use super::panel::InfoPanel;
use crate::{
    assets::IconName,
    editor::{
        file::note_history,
        history::{HistoryTimeline, can_show_history},
    },
    t,
    theme::{ActiveTheme as _, Theme},
    ui::{FocusRing as _, HoverFill, HoverFilled as _, IconButton, WindowDrag as _},
};

const HEADER_HEIGHT: f32 = 58.;

fn tab(
    id: &'static str,
    label: SharedString,
    is_on: bool,
    theme: &Theme,
    cx: &gpui::App,
) -> Stateful<Div> {
    let colors = theme.colors;
    div()
        .id(id)
        .debug_selector(move || id.into())
        .flex()
        .items_center()
        .h(theme.scale.text.sm * 2.)
        .px(px(8.))
        .rounded(theme.radius.md)
        .text_size(theme.scale.text.sm)
        .font_weight(FontWeight::MEDIUM)
        .line_height(relative(1.))
        .whitespace_nowrap()
        .keeps_window_still()
        .cursor_pointer()
        .tab_index(0)
        .inner_focus_ring(cx)
        .map(|tab| match is_on {
            true => tab.bg(colors.state_on).text_color(colors.text_primary),
            false => tab
                .text_color(colors.text_secondary)
                .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                .hover(move |style| style.text_color(colors.text_primary)),
        })
        .child(label)
}

impl InfoPanel {
    fn show_information(&mut self, cx: &mut Context<Self>) {
        self.timeline = None;
        cx.notify();
    }

    fn show_history(&mut self, cx: &mut Context<Self>) {
        if self.timeline.is_none() {
            let history = note_history(&self.context, cx);
            self.timeline = history.map(|history| cx.new(|cx| HistoryTimeline::new(history, cx)));
            cx.notify();
        }
    }

    pub(super) fn header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let shows_history = self.timeline.is_some();
        let information = t!("editor:infoSidebar.infoTab");
        let information = tab("info-tab-info", information, !shows_history, &theme, cx)
            .on_click(cx.listener(|panel, _, _, cx| panel.show_information(cx)));
        let history = can_show_history(&self.context, cx).then(|| {
            let history = t!("editor:infoSidebar.historyTab");
            tab("info-tab-history", history, shows_history, &theme, cx)
                .on_click(cx.listener(|panel, _, _, cx| panel.show_history(cx)))
        });
        div()
            .id("info-header")
            .drags_window()
            .flex()
            .flex_none()
            .items_center()
            .justify_between()
            .h(theme.scale.px(HEADER_HEIGHT - 4.))
            .pl(px(8.))
            .pr(px(16.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(2.))
                    .child(information)
                    .children(history),
            )
            .child(
                IconButton::new("close-info", IconName::Cancel01Icon)
                    .icon_size(theme.scale.icon.lg)
                    .hint(t!("editor:infoSidebar.close"))
                    .on_click(cx.listener(|panel, _, _, cx| panel.close(cx))),
            )
    }
}

use glyph_core::{ai_chat::ChatStatus, settings::SettingsTab};
use gpui::{Context, FontWeight, IntoElement, Window, div, prelude::*, px, relative};

use super::{ACTION_GAP, ACTION_ICON, ACTION_SIZE, AssistantView, PAGE_WIDTH, Place};
use crate::{
    ai::assistant::Assistant,
    assets::IconName,
    commands::Command,
    settings::open_settings,
    t,
    theme::ActiveTheme as _,
    ui::{
        FocusRing as _, Hint, HoverFill, HoverFilled as _, IconButton, Named as _, WindowDrag as _,
    },
};

const HEADER_HEIGHT: f32 = 58.;
const TAB_HEIGHT: f32 = 26.;

impl AssistantView {
    fn toggle_history(&mut self, cx: &mut Context<Self>) {
        self.is_history_open = !self.is_history_open;
        if self.is_history_open {
            self.assistant.update(cx, Assistant::read_history);
        }
        cx.notify();
    }

    pub(super) fn header(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let is_open = self.is_history_open;
        let recent = div()
            .id("recent-chats")
            .named_button(t!("ai.panel.recentChats"))
            .aria_expanded(is_open)
            .debug_selector(|| "recent-chats".into())
            .flex()
            .items_center()
            .h(px(TAB_HEIGHT))
            .px(px(8.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.sm)
            .line_height(relative(1.))
            .font_weight(FontWeight::MEDIUM)
            .whitespace_nowrap()
            .keeps_window_still()
            .cursor_pointer()
            .tab_index(0)
            .inner_focus_ring(cx)
            .map(|tab| match is_open {
                true => tab.bg(colors.bg_active).text_color(colors.text_primary),
                false => tab
                    .text_color(colors.text_secondary)
                    .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                    .hover(move |style| style.text_color(colors.text_primary)),
            })
            .child(t!("ai.panel.recentChats"))
            .on_click(cx.listener(|view, _, _, cx| view.toggle_history(cx)));
        let is_streaming = matches!(
            self.assistant.read(cx).conversation().status(),
            ChatStatus::Streaming
        );
        let icon_size = theme.scale.px(ACTION_ICON);
        let start_over = IconButton::new("new-chat", IconName::ChatAdd01Icon)
            .size(theme.scale.px(ACTION_SIZE))
            .icon_size(icon_size)
            .disabled(is_streaming)
            .hint(t!("ai.panel.newChat"))
            .on_click(cx.listener(|view, _, window, cx| view.start_over(window, cx)));
        let settings = IconButton::new("ai-settings", IconName::Settings01Icon)
            .size(theme.scale.px(ACTION_SIZE))
            .icon_size(icon_size)
            .hint(t!("ai.panel.settings"))
            .on_click(|_, window, cx| open_settings(Some(SettingsTab::Ai), window, cx));
        let is_sidebar = self.place == Place::Sidebar;
        let close = is_sidebar.then(|| {
            IconButton::new("close-assistant", IconName::LayoutAlignRightIcon)
                .size(theme.scale.px(ACTION_SIZE))
                .icon_size(icon_size)
                .hint(Hint::new(t!("ai.panel.close")).with_command(Command::ToggleAi))
                .on_click(cx.listener(|view, _, _, cx| view.close(cx)))
        });
        let side = (window.viewport_size().width * 0.03).clamp(px(16.), px(36.));
        let row = div()
            .flex()
            .flex_none()
            .w_full()
            .items_center()
            .justify_between()
            .child(recent)
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(ACTION_GAP))
                    .child(start_over)
                    .child(settings)
                    .children(close),
            );
        if is_sidebar {
            return div()
                .id("assistant-header")
                .drags_window()
                .flex_none()
                .child(row.h(theme.scale.px(HEADER_HEIGHT - 4.)).px(px(4.)))
                .into_any_element();
        }
        row.py(px(12.))
            .px(side)
            .max_w(px(PAGE_WIDTH))
            .mx_auto()
            .into_any_element()
    }
}

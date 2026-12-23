use glyph_core::ai_chat::ChatStatus;
use gpui::{AnyElement, Context, IntoElement, SharedString, Window, div, prelude::*, px, relative};

use super::AssistantView;
use crate::{assets::IconName, t, theme::ActiveTheme as _, ui::IconButton};

type Dismiss = fn(&mut AssistantView, &mut Context<AssistantView>);

impl AssistantView {
    fn shown_errors(
        &self,
        cx: &Context<Self>,
    ) -> Vec<(&'static str, SharedString, Option<Dismiss>)> {
        let assistant = self.assistant.read(cx);
        let failure: Option<SharedString> = match assistant.conversation().status() {
            ChatStatus::Failed(error) => Some(error.clone().into()),
            _ => None,
        };
        let dismiss_failure: Dismiss = |view, cx| {
            view.assistant
                .update(cx, |assistant, cx| assistant.dismiss_error(cx));
        };
        let dismiss_action: Dismiss = |view, cx| {
            view.action_error = None;
            cx.notify();
        };
        let history = assistant.history().error.clone();
        [
            ("chat-error", failure, Some(dismiss_failure)),
            (
                "action-error",
                self.action_error.clone(),
                Some(dismiss_action),
            ),
            ("profile-error", assistant.profile_error().cloned(), None),
            ("history-error", history, None),
        ]
        .into_iter()
        .filter_map(|(id, error, dismiss)| Some((id, error?, dismiss)))
        .collect()
    }

    pub(super) fn errors(&self, window: &Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let theme = cx.theme().clone();
        let colors = theme.colors;
        self.shown_errors(cx)
            .into_iter()
            .map(|(id, error, dismiss)| {
                let close = dismiss.map(|dismiss| {
                    IconButton::new(("dismiss", error.len()), IconName::Close)
                        .size(px(18.))
                        .icon_size(theme.scale.icon.xs)
                        .color(colors.status_danger_fg)
                        .hint(t!("commandPalette.footer.dismiss"))
                        .on_click(cx.listener(move |view, _, _, cx| dismiss(view, cx)))
                });
                let message = div()
                    .id(id)
                    .debug_selector(move || id.into())
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap(px(8.))
                    .py(px(6.))
                    .px(px(10.))
                    .rounded(theme.radius.md)
                    .border_1()
                    .border_color(colors.status_danger_border)
                    .bg(colors.status_danger_bg)
                    .text_color(colors.status_danger_fg)
                    .text_size(theme.scale.text.xs)
                    .line_height(relative(1.5))
                    .child(div().flex_1().min_w_0().child(error))
                    .children(close);
                self.column(window)
                    .flex_none()
                    .py(px(6.))
                    .child(message)
                    .into_any_element()
            })
            .collect()
    }
}

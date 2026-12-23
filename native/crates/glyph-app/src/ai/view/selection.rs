use gpui::{Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px, relative};
use gpui_component::input::InputContent;

use super::AssistantView;
use crate::{
    ai::assistant::PickedText,
    assets::IconName,
    editor::PassageEdit,
    t,
    theme::ActiveTheme as _,
    ui::{Button, ButtonSize, ButtonVariant, IconButton},
};

const TEXT_HEIGHT: f32 = 76.;

pub struct HeldSelection {
    pub picked: PickedText,
    pub answered: usize,
}

impl AssistantView {
    fn answer_about_selection(&self, held: &HeldSelection, cx: &Context<Self>) -> Option<String> {
        let assistant = self.assistant.read(cx);
        if assistant.is_awaiting_reply() {
            return None;
        }
        let messages = assistant.conversation().messages();
        let answer = messages
            .get(held.answered..)?
            .iter()
            .rfind(|message| message.role == "assistant")?;
        let answer = answer.content.trim();
        (!answer.is_empty()).then(|| answer.to_owned())
    }

    fn apply_answer(&mut self, edit: PassageEdit, answer: &str, cx: &mut Context<Self>) {
        let Some(held) = &self.selection else {
            return;
        };
        match held.picked.source.apply(edit, answer, cx) {
            Ok(()) => {
                self.selection = None;
                self.action_error = None;
            }
            Err(error) => self.action_error = Some(error),
        }
        cx.notify();
    }

    pub(super) fn selection_card(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let held = self.selection.as_ref()?;
        let answer = self.answer_about_selection(held, cx);
        let can_ask = self.assistant.read(cx).can_ask();
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let small = |id: &'static str, label: SharedString| {
            Button::new(id, label)
                .variant(ButtonVariant::Outline)
                .size(ButtonSize::Small)
        };
        let ask = |id: &'static str, label: SharedString, prompt: fn() -> SharedString| {
            small(id, label)
                .disabled(!can_ask)
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.ask(InputContent::new(""), prompt().into(), cx);
                }))
        };
        let summarize = ask("ask-summarize", t!("editor:selectionAi.summarize"), || {
            t!("editor:selectionAi.summarizePrompt")
        });
        let rephrase = ask("ask-rephrase", t!("editor:selectionAi.rephrase"), || {
            t!("editor:selectionAi.rephrasePrompt")
        });
        let edits = answer.map(|answer| {
            let edit = |id: &'static str, label: SharedString, edit: PassageEdit| {
                let answer = answer.clone();
                small(id, label).on_click(cx.listener(move |view, _, _, cx| {
                    view.apply_answer(edit, &answer, cx);
                }))
            };
            let (replace, below) = (
                t!("editor:selectionAi.replace"),
                t!("editor:selectionAi.insertBelow"),
            );
            [
                edit("apply-replace", replace, PassageEdit::Replace),
                edit("apply-below", below, PassageEdit::InsertBelow),
            ]
        });
        let close = IconButton::new("close-selection", IconName::Close)
            .icon_size(theme.scale.icon.xs)
            .hint(t!("editor:selectionAi.close"))
            .on_click(cx.listener(|view, _, _, cx| {
                view.selection = None;
                cx.notify();
            }));
        let title = div()
            .flex()
            .items_center()
            .justify_between()
            .text_size(theme.scale.text.xs)
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors.text_primary)
            .child(t!("editor:selectionAi.title"))
            .child(close);
        let text = SharedString::from(held.picked.passage.text.clone());
        let card = div()
            .py(px(8.))
            .px(px(10.))
            .border_l_2()
            .border_color(colors.border_strong)
            .child(title)
            .child(
                div()
                    .id("selection-text")
                    .max_h(px(TEXT_HEIGHT))
                    .overflow_y_scroll()
                    .text_size(theme.scale.text.xs)
                    .line_height(relative(1.45))
                    .text_color(colors.text_secondary)
                    .child(text),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .mt(px(8.))
                    .child(summarize)
                    .child(rephrase)
                    .children(edits.into_iter().flatten()),
            );
        Some(
            self.column(window)
                .debug_selector(|| "assistant-selection".into())
                .flex_none()
                .pb(px(8.))
                .child(card),
        )
    }
}

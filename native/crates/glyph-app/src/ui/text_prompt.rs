use std::rc::Rc;

use gpui::{App, AppContext as _, SharedString, Window, div, prelude::*, px};
use gpui_component::{
    WindowExt as _,
    input::{InputEvent, InputState},
};

use super::{Button, ButtonVariant, DialogSpec, TextField, Toast};
use crate::{
    platform::{TextAnswer, TextQuestion, ask_for_text},
    theme::ActiveTheme as _,
};

type Check = Rc<dyn Fn(&str) -> Result<String, SharedString>>;
type Submit = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct TextPrompt {
    pub title: SharedString,
    pub description: SharedString,
    pub value: SharedString,
    pub placeholder: SharedString,
    pub confirm: SharedString,
    pub cancel: SharedString,
}

impl TextPrompt {
    pub fn open(
        self,
        window: &mut Window,
        cx: &mut App,
        check: impl Fn(&str) -> Result<String, SharedString> + 'static,
        on_submit: impl Fn(String, &mut Window, &mut App) + 'static,
    ) {
        self.show((Rc::new(check), Rc::new(on_submit)), window, cx);
    }

    fn show(self, answers: (Check, Submit), window: &mut Window, cx: &mut App) {
        let question = TextQuestion {
            title: self.title.clone(),
            description: self.description.clone(),
            value: self.value.clone(),
            placeholder: self.placeholder.clone(),
            confirm: self.confirm.clone(),
            cancel: self.cancel.clone(),
        };
        match ask_for_text(&question, window, cx) {
            Some(answer) => self.follow(answer, answers, window, cx),
            None => self.draw(answers, window, cx),
        }
    }

    fn follow(
        mut self,
        answer: TextAnswer,
        answers: (Check, Submit),
        window: &mut Window,
        cx: &mut App,
    ) {
        window
            .spawn(cx, async move |cx| {
                let Ok(Some(written)) = answer.await else {
                    return;
                };
                let shown = cx.update(|window, cx| match answers.0(&written) {
                    Ok(value) => answers.1(value, window, cx),
                    Err(message) => {
                        Toast::error(message).show(window, cx);
                        self.value = written.into();
                        self.show(answers, window, cx);
                    }
                });
                if let Err(error) = shown {
                    tracing::debug!(%error, "the window closed before its prompt was answered");
                }
            })
            .detach();
    }

    fn draw(self, (check, on_submit): (Check, Submit), window: &mut Window, cx: &mut App) {
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .default_value(self.value)
                .placeholder(self.placeholder)
        });
        let error = cx.new(|_| None::<SharedString>);
        let clear = error.clone();
        let submit = {
            let (input, error) = (input.clone(), error.clone());
            Rc::new(move |window: &mut Window, cx: &mut App| {
                let written = input.read(cx).value();
                match check(&written) {
                    Ok(value) => {
                        window.close_dialog(cx);
                        on_submit(value, window, cx);
                    }
                    Err(message) => error.update(cx, |error, cx| {
                        *error = Some(message);
                        cx.notify();
                    }),
                }
            })
        };
        let entered = submit.clone();
        let events = window.subscribe(&input, cx, move |_, event, window, cx| match event {
            InputEvent::PressEnter { .. } => entered(window, cx),
            InputEvent::Change => clear.update(cx, |error, cx| {
                *error = None;
                cx.notify();
            }),
            InputEvent::Focus | InputEvent::Blur => {}
        });
        let events = Rc::new(events);
        let (confirm, cancel) = (self.confirm, self.cancel);
        let field = input.clone();
        DialogSpec::new(self.title)
            .description(self.description)
            .body(move |_, cx| {
                let _subscribed = events.clone();
                let theme = cx.theme();
                let message = error.read(cx).clone();
                div()
                    .flex()
                    .flex_col()
                    .gap(px(6.))
                    .child(TextField::new(&field).invalid(message.is_some()))
                    .children(message.map(|message| {
                        div()
                            .text_size(theme.scale.text.sm)
                            .text_color(theme.colors.text_error)
                            .child(message)
                    }))
            })
            .footer(move |_, _| {
                let submit = submit.clone();
                div()
                    .flex()
                    .gap(px(8.))
                    .child(
                        Button::new("prompt-cancel", cancel.clone())
                            .variant(ButtonVariant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx)),
                    )
                    .child(
                        Button::new("prompt-confirm", confirm.clone())
                            .variant(ButtonVariant::Primary)
                            .on_click(move |_, window, cx| submit(window, cx)),
                    )
            })
            .open(window, cx);
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }
}

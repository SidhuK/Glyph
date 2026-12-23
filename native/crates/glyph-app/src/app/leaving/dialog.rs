use std::{cell::RefCell, path::Path, rc::Rc};

use futures::channel::oneshot;
use gpui::{App, Div, SharedString, Window, div, prelude::*, px};
use gpui_component::WindowExt as _;

use crate::{
    app::saves::Unsaved,
    t,
    ui::{Button, ButtonVariant, DialogSpec},
};

const DIALOG_WIDTH: f32 = 560.;

#[derive(Clone, Copy)]
pub(super) enum Choice {
    TryAgain,
    SaveCopy,
    Discard,
}

type Answer = Rc<RefCell<Option<oneshot::Sender<Choice>>>>;

fn choice_button(
    id: &'static str,
    label: SharedString,
    variant: ButtonVariant,
    choice: Option<Choice>,
    answer: &Answer,
) -> Div {
    let answer = answer.clone();
    let button = Button::new(id, label)
        .variant(variant)
        .on_click(move |_, window, cx| {
            give(&answer, choice);
            window.close_dialog(cx);
        });
    div().debug_selector(move || id.into()).child(button)
}

fn give(answer: &Answer, choice: Option<Choice>) {
    if let Some((answer, choice)) = answer.take().zip(choice)
        && answer.send(choice).is_err()
    {
        tracing::debug!("nothing waits for this answer any more");
    }
}

pub(super) fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or_default();
    name.to_string_lossy().into_owned()
}

fn description(error: &str, unsaved: &[Unsaved]) -> SharedString {
    if unsaved.is_empty() {
        return error.to_owned().into();
    }
    let names: Vec<_> = unsaved.iter().map(|file| file_name(&file.path)).collect();
    t!(
        "windows.unsavedFiles",
        names = names.join(", "),
        message = error
    )
}

pub(super) fn ask(
    error: &str,
    unsaved: &[Unsaved],
    window: &mut Window,
    cx: &mut App,
) -> oneshot::Receiver<Choice> {
    let (sender, answered) = oneshot::channel();
    let answer: Answer = Rc::new(RefCell::new(Some(sender)));
    let confirmed = answer.clone();
    let can_copy = !unsaved.is_empty();
    DialogSpec::new(t!("windows.unsavedTitle"))
        .description(description(error, unsaved))
        .width(px(DIALOG_WIDTH))
        .footer(move |_, _| {
            let button =
                |id, label, variant, choice| choice_button(id, label, variant, choice, &answer);
            div()
                .flex()
                .flex_wrap()
                .justify_end()
                .gap(px(8.))
                .child(button(
                    "unsaved-cancel",
                    t!("folio.delete.cancel"),
                    ButtonVariant::Outline,
                    None,
                ))
                .child(button(
                    "unsaved-discard",
                    t!("windows.discard"),
                    ButtonVariant::Destructive,
                    Some(Choice::Discard),
                ))
                .when(can_copy, |footer| {
                    footer.child(button(
                        "unsaved-copy",
                        t!("windows.unsavedCopy"),
                        ButtonVariant::Outline,
                        Some(Choice::SaveCopy),
                    ))
                })
                .child(button(
                    "unsaved-again",
                    t!("windows.unsavedAgain"),
                    ButtonVariant::Primary,
                    Some(Choice::TryAgain),
                ))
        })
        .on_confirm(move |_, _| give(&confirmed, Some(Choice::TryAgain)))
        .open(window, cx);
    answered
}

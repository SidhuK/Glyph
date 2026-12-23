use std::{
    cell::RefCell,
    path::{Path, PathBuf},
    rc::Rc,
};

use futures::channel::oneshot;
use glyph_core::api::{file_copy_write, unsaved_copy_beside, unsaved_copy_names};
use gpui::{
    AnyWindowHandle, App, AppContext as _, AsyncApp, AsyncWindowContext, Div, SharedString, Task,
    Window, div, prelude::*, px,
};
use gpui_component::WindowExt as _;

use super::saves::{Saves, Unsaved, all_saves};
use crate::{
    t,
    ui::{Button, ButtonVariant, DialogSpec, Toast},
    windows::reveal,
};

const DIALOG_WIDTH: f32 = 560.;

#[derive(Clone, Copy)]
enum Choice {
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

fn file_name(path: &Path) -> String {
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

fn ask(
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

async fn copy(file: &Unsaved, cx: &mut AsyncWindowContext) -> Result<bool, String> {
    let failed = |error: anyhow::Error| error.to_string();
    let original = file.path.clone();
    let folder = original.parent().unwrap_or(Path::new("/")).to_owned();
    let name = file_name(&original);
    let name = unsaved_copy_names(&name).next().unwrap_or_default();
    let content = cx.update(|_, cx| (file.content)(cx)).map_err(failed)?;
    let content = content.await?;
    let chosen = cx
        .update(|_, cx| cx.prompt_for_new_path(&folder, Some(&name)))
        .map_err(failed)?;
    let written = match chosen.await {
        Ok(Ok(Some(path))) => cx.background_spawn(async move {
            file_copy_write(&path, &content)?;
            Ok::<_, String>(path)
        }),
        Ok(Ok(None)) => return Ok(false),
        Ok(Err(_)) | Err(_) => {
            cx.background_spawn(async move { unsaved_copy_beside(&original, &content) })
        }
    };
    let name = file_name(&written.await?);
    cx.update(|window, cx| {
        Toast::success(t!("windows.unsavedCopied", name = name)).show(window, cx);
    })
    .map_err(failed)?;
    Ok(true)
}

async fn copy_all(unsaved: &[Unsaved], cx: &mut AsyncWindowContext) -> Result<bool, String> {
    for file in unsaved {
        if !copy(file, cx).await? {
            return Ok(false);
        }
    }
    Ok(true)
}

struct Failure {
    error: String,
    unsaved: Vec<Unsaved>,
}

async fn save(
    leaving: &Leaving,
    cx: &mut AsyncWindowContext,
) -> anyhow::Result<Result<(), Failure>> {
    let saved = cx.update(|_, cx| leaving.saves.flush(cx))?.await;
    let Err(error) = saved else {
        return Ok(Ok(()));
    };
    tracing::error!(%error, "open files could not be saved");
    let unsaved = cx.update(|_, cx| leaving.unsaved(cx))?;
    if leaving.only.is_some() && unsaved.is_empty() {
        return Ok(Ok(()));
    }
    let reason = unsaved.iter().find_map(|file| file.reason.clone());
    let error = reason.map_or(error, |reason| reason.to_string());
    Ok(Err(Failure { error, unsaved }))
}

pub struct Leaving {
    saves: Saves,
    only: Option<PathBuf>,
}

impl Leaving {
    pub fn all(saves: Saves) -> Self {
        Self { saves, only: None }
    }

    pub fn one(saves: Saves, file: PathBuf) -> Self {
        Self {
            saves,
            only: Some(file),
        }
    }

    fn unsaved(&self, cx: &App) -> Vec<Unsaved> {
        let mut unsaved = self.saves.unsaved(cx);
        unsaved.retain(|file| self.only.as_ref().is_none_or(|only| *only == file.path));
        unsaved
    }

    pub async fn is_allowed(self, cx: &mut AsyncWindowContext) -> anyhow::Result<bool> {
        let Some(_asking) = self.saves.ask() else {
            return Ok(false);
        };
        cx.update(|_, cx| self.saves.finish_typing(cx))?;
        let mut failure = save(&self, cx).await?.err();
        while let Some(Failure { error, unsaved }) = failure.take() {
            let answer = cx.update(|window, cx| {
                reveal(window, cx);
                ask(&error, &unsaved, window, cx)
            })?;
            match answer.await {
                Ok(Choice::TryAgain) => failure = save(&self, cx).await?.err(),
                Ok(Choice::Discard) => discard(&unsaved, cx)?,
                Ok(Choice::SaveCopy) => match copy_all(&unsaved, cx).await {
                    Ok(true) => discard(&unsaved, cx)?,
                    Ok(false) => failure = Some(Failure { error, unsaved }),
                    Err(error) => failure = Some(Failure { error, unsaved }),
                },
                Err(oneshot::Canceled) => return Ok(false),
            }
        }
        Ok(true)
    }

    pub fn then(
        self,
        window: &mut Window,
        cx: &mut App,
        act: impl FnOnce(&mut Window, &mut App) + 'static,
    ) {
        let work = window.spawn(cx, async move |cx| {
            if self.is_allowed(cx).await? {
                cx.update(act)?;
            }
            anyhow::Ok(())
        });
        work.detach_and_log_err(cx);
    }
}

pub struct Refusal {
    window: AnyWindowHandle,
    saves: Saves,
}

pub fn save_everything(cx: &mut App) -> Task<Vec<Refusal>> {
    let saves = all_saves(cx).into_iter();
    let running: Vec<_> = saves
        .map(|(window, saves)| {
            saves.finish_typing(cx);
            (saves.flush(cx), Refusal { window, saves })
        })
        .collect();
    cx.spawn(async move |_| {
        let mut refused = Vec::new();
        for (saved, refusal) in running {
            if saved.await.is_err() {
                refused.push(refusal);
            }
        }
        refused
    })
}

pub async fn may_leave_all(refused: Vec<Refusal>, cx: &mut AsyncApp) -> bool {
    for Refusal { window, saves } in refused {
        let asked = cx.update_window(window, |_, window, cx| {
            window.spawn(cx, async move |cx| Leaving::all(saves).is_allowed(cx).await)
        });
        let answer = match asked {
            Ok(asked) => asked.await,
            Err(error) => Err(error),
        };
        match answer {
            Ok(true) => {}
            Ok(false) => return false,
            Err(error) => tracing::warn!(%error, "a window closed while it was saved"),
        }
    }
    true
}

fn discard(unsaved: &[Unsaved], cx: &mut AsyncWindowContext) -> anyhow::Result<()> {
    cx.update(|_, cx| unsaved.iter().for_each(|file| (file.discard)(cx)))
}

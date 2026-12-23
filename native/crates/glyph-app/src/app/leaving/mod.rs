mod dialog;

use std::path::{Path, PathBuf};

use futures::channel::oneshot;
use glyph_core::api::{file_copy_write, unsaved_copy_beside, unsaved_copy_names};
use gpui::{AnyWindowHandle, App, AppContext as _, AsyncApp, AsyncWindowContext, Task, Window};

use self::dialog::{Choice, ask, file_name};
use super::saves::{Saves, Unsaved, all_saves};
use crate::{t, ui::Toast, windows::reveal};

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

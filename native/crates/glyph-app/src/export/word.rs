use std::path::PathBuf;

use glyph_core::{
    api::{document_write_docx, docx_bytes, docx_file_name},
    rel_path::display_name_from_path,
};
use gpui::{App, AsyncWindowContext, Window};

use super::{Source, active_note, pictures::Pages, show_failure};
use crate::{shell::ShellContext, t, ui::Toast};

const EXTENSION: &str = ".docx";

fn suggested_name(path: &str) -> Result<String, String> {
    let name = display_name_from_path(path).trim().to_owned();
    let name = if name.is_empty() {
        t!("documentExport.untitled").to_string()
    } else {
        name
    };
    docx_file_name(&format!("{name}{EXTENSION}"))
}

async fn choose_file(
    folder: PathBuf,
    mut name: String,
    cx: &mut AsyncWindowContext,
) -> Result<Option<PathBuf>, String> {
    let mut folder = folder;
    loop {
        let asked = cx.update(|_, cx| cx.prompt_for_new_path(&folder, Some(&name)));
        let chosen = asked.map_err(|error| error.to_string())?.await;
        let chosen = chosen.map_err(|error| error.to_string())?;
        let Some(path) = chosen.map_err(|error| error.to_string())? else {
            return Ok(None);
        };
        let file = path.file_name().and_then(|file| file.to_str());
        let file = file.ok_or("the file name cannot be used")?;
        if file.to_lowercase().ends_with(EXTENSION) {
            return Ok(Some(path));
        }
        name = format!("{file}{EXTENSION}");
        let named = path.with_file_name(&name);
        let checked = named.clone();
        let is_taken = cx
            .background_executor()
            .spawn(async move { checked.exists() });
        if !is_taken.await {
            return Ok(Some(named));
        }
        folder = path.parent().map_or(folder, PathBuf::from);
    }
}

async fn save(
    source: Source,
    folder: PathBuf,
    name: String,
    cx: &mut AsyncWindowContext,
) -> Result<bool, String> {
    let Some(path) = choose_file(folder, name, cx).await? else {
        return Ok(false);
    };
    let access = source.access.clone();
    let built = cx.update(|_, cx| source.build(Pages::Word, cx, docx_bytes));
    let bytes = built.map_err(|error| error.to_string())?.await?;
    let written = cx.background_executor().spawn(async move {
        document_write_docx(&access.core, &access.window, &access.space, &path, &bytes)
    });
    written.await?;
    Ok(true)
}

fn fail(error: &str, window: &mut Window, cx: &mut App) {
    let title = t!("documentExport.docxFailed");
    show_failure(title, t!("documentExport.tryAgain"), error, window, cx);
}

pub(super) fn export(context: &ShellContext, window: &mut Window, cx: &mut App) {
    let Some(path) = active_note(context, cx) else {
        return;
    };
    let prepared = suggested_name(&path)
        .and_then(|name| Source::of(path, context, cx).map(|source| (name, source)));
    let (name, source) = match prepared {
        Ok(prepared) => prepared,
        Err(error) => return fail(&error, window, cx),
    };
    let folder = context.absolute("");
    window
        .spawn(cx, async move |cx| {
            let saved = save(source, folder, name, cx).await;
            let shown = cx.update(|window, cx| match saved {
                Ok(true) => {
                    Toast::success(t!("documentExport.docxComplete")).show(window, cx);
                }
                Ok(false) => {}
                Err(error) => fail(&error, window, cx),
            });
            if let Err(error) = shown {
                tracing::warn!(%error, "the window closed before its note was exported");
            }
        })
        .detach();
}

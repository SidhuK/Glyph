mod drawings;
mod pictures;
mod print;
#[cfg(test)]
mod tests;
mod word;

use std::thread;

use glyph_core::{
    Core,
    api::{ExportDocument, Pictures, space_read_text},
    rel_path::is_markdown_path,
};
use gpui::{App, AppContext as _, SharedString, Task, Window};

use self::pictures::Pages;
use crate::{
    commands::Command,
    editor::open_note,
    shell::{ShellContext, SpaceAccess, register_for_space_when},
    ui::Toast,
};

const STACK_BYTES: usize = 16 * 1024 * 1024;

fn active_note(context: &ShellContext, cx: &App) -> Option<String> {
    let path = context.navigation.read(cx).tabs().active_note_path()?;
    is_markdown_path(path).then(|| path.to_string())
}

struct Source {
    path: String,
    shown_text: Option<String>,
    access: SpaceAccess,
}

impl Source {
    fn of(path: String, context: &ShellContext, cx: &App) -> Result<Self, String> {
        let note = open_note(context, cx);
        let session = note.map(|note| note.read(cx).session().clone());
        let session = session.filter(|session| session.read(cx).is_loaded());
        let shown_text = session.map(|session| session.read(cx).text()).transpose()?;
        let access = context.access();
        Ok(Self {
            path,
            shown_text,
            access,
        })
    }

    fn build<T: Send + 'static>(
        self,
        pages: Pages,
        cx: &App,
        write: impl FnOnce(&ExportDocument, &Pictures) -> Result<T, String> + Send + 'static,
    ) -> Task<Result<T, String>> {
        let work = move || {
            let document = self.read()?;
            let pictures = pages.pictures(&document, &self.path, &self.access)?;
            write(&document, &pictures)
        };
        cx.background_spawn(async move {
            let thread = thread::Builder::new()
                .name("note export".into())
                .stack_size(STACK_BYTES)
                .spawn(work)
                .map_err(|error| error.to_string())?;
            let stopped = |_| Err("the export stopped before it was done".to_owned());
            thread.join().unwrap_or_else(stopped)
        })
    }

    fn read(&self) -> Result<ExportDocument, String> {
        let SpaceAccess { core, window, .. } = &self.access;
        let markdown = match &self.shown_text {
            Some(text) => text.clone(),
            None => read_note(core, window, &self.path)?,
        };
        ExportDocument::read(&markdown, &self.path)
    }
}

fn read_note(core: &Core, window: &str, path: &str) -> Result<String, String> {
    space_read_text(core, window, path.to_owned()).map(|note| note.text)
}

fn show_failure(
    title: SharedString,
    advice: SharedString,
    error: &str,
    window: &mut Window,
    cx: &mut App,
) {
    tracing::error!(%error, "the note was not exported");
    Toast::error(title).description(advice).show(window, cx);
}

pub fn init(cx: &mut App) {
    let has_note = |context: &ShellContext, cx: &App| active_note(context, cx).is_some();
    register_for_space_when(Command::ExportNoteDocx, cx, has_note, word::export);
    register_for_space_when(Command::PrintNote, cx, has_note, print::print);
}

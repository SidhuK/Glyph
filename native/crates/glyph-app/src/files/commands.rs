use glyph_core::{
    api::note_send_to_inbox,
    dates::periods::PeriodKind,
    rel_path::{is_markdown_path, is_same_or_inside},
};
use gpui::{App, Window};

use crate::{
    commands::Command,
    shell::{ShellContext, register_for_space, register_for_space_when},
    t,
    ui::report_error,
};

const PERIODS: [(Command, PeriodKind); 3] = [
    (Command::OpenWeeklyNote, PeriodKind::Week),
    (Command::OpenMonthlyNote, PeriodKind::Month),
    (Command::OpenQuarterlyNote, PeriodKind::Quarter),
];

pub fn init(cx: &mut App) {
    register_for_space(Command::NewNote, cx, |context, window, cx| {
        let dir = context.new_note_dir(cx);
        context.create_note(&dir, None, true, window, cx);
    });
    register_for_space(Command::NewCanvas, cx, |context, window, cx| {
        let dir = context.new_note_dir(cx);
        context.create_canvas(&dir, window, cx);
    });
    register_for_space(Command::NewFolder, cx, |context, window, cx| {
        let dir = context.selected_dir(cx);
        context.create_folder(&dir, window, cx);
    });
    register_for_space(Command::CreateFromTemplate, cx, |context, window, cx| {
        let dir = context.selected_dir(cx);
        context.create_from_template(&dir, window, cx);
    });
    register_for_space(Command::ImportFiles, cx, |context, window, cx| {
        let dir = context.selected_dir(cx);
        context.import_files(&dir, window, cx);
    });
    register_for_space(Command::ImportFolder, cx, |context, window, cx| {
        let dir = context.selected_dir(cx);
        context.import_folder(&dir, window, cx);
    });
    periods(cx);
    open_file(cx);
    collections(cx);
}

fn periods(cx: &mut App) {
    register_for_space(Command::OpenDailyNote, cx, |context, window, cx| {
        context.open_current_period(PeriodKind::Day, window, cx);
    });
    for (command, kind) in PERIODS {
        register_for_space_when(
            command,
            cx,
            move |context, cx| context.settings(cx).daily_notes.is_enabled(kind),
            move |context, window, cx| context.open_current_period(kind, window, cx),
        );
    }
}

fn with_file(
    command: Command,
    cx: &mut App,
    suits: impl Fn(&ShellContext, &str, &App) -> bool + 'static,
    act: impl Fn(&ShellContext, &str, &mut Window, &mut App) + 'static,
) {
    register_for_space_when(
        command,
        cx,
        move |context, cx| {
            context
                .open_path(cx)
                .is_some_and(|path| suits(context, &path, cx))
        },
        move |context, window, cx| {
            if let Some(path) = context.open_path(cx) {
                act(context, &path, window, cx);
            }
        },
    );
}

fn open_file(cx: &mut App) {
    with_file(
        Command::DuplicateCurrentNote,
        cx,
        |_, path, _| is_markdown_path(path),
        |context, path, window, cx| {
            context
                .layout
                .update(cx, |layout, cx| layout.set_sidebar_collapsed(false, cx));
            context.duplicate_file(path, window, cx);
        },
    );
    with_file(
        Command::TogglePinActiveFile,
        cx,
        |_, _, _| true,
        |context, path, window, cx| context.toggle_pin(path, window, cx),
    );
}

fn collections(cx: &mut App) {
    let suits = |archived: bool| {
        move |context: &ShellContext, path: &str, cx: &App| {
            let is_ready = matches!(context.files.read(cx).archived(), Some(Ok(_)));
            is_markdown_path(path)
                && is_ready
                && context.settings(cx).archive.enabled
                && context.files.read(cx).is_archived(path) == archived
        }
    };
    with_file(
        Command::ArchiveNote,
        cx,
        suits(false),
        |context, path, window, cx| {
            context.set_archived(vec![path.to_owned()], true, window, cx);
        },
    );
    with_file(
        Command::UnarchiveNote,
        cx,
        suits(true),
        |context, path, window, cx| {
            context.set_archived(vec![path.to_owned()], false, window, cx);
        },
    );
    with_file(
        Command::SendNoteToInbox,
        cx,
        |context, path, cx| {
            let settings = context.settings(cx);
            let files = context.files.read(cx);
            let archived = files.is_archived(path);
            settings
                .note_creation
                .default_folder
                .as_deref()
                .filter(|inbox| !inbox.is_empty())
                .is_some_and(|inbox| {
                    let can_leave = !archived || settings.archive.enabled;
                    is_markdown_path(path)
                        && matches!(files.archived(), Some(Ok(_)))
                        && can_leave
                        && (archived || !is_same_or_inside(path, inbox))
                })
        },
        ShellContext::send_to_inbox,
    );
}

impl ShellContext {
    pub fn send_to_inbox(&self, path: &str, window: &mut Window, cx: &mut App) {
        let Some(inbox) = self.settings(cx).note_creation.default_folder.clone() else {
            return;
        };
        let from = path.to_owned();
        let saved = self.saves.flush(cx);
        self.finish(saved, window, cx, move |context, saved, window, cx| {
            if let Err(error) = saved {
                tracing::error!(%error, "the note could not be saved before moving");
                let reason = t!("noteCollections.unsaved");
                return report_error(t!("noteCollections.actionFailed"), &reason, window, cx);
            }
            let (path, space) = (from.clone(), context.space.to_string());
            let work = context.run(cx, move |core, window| {
                note_send_to_inbox(core, window, &path, &inbox, &space)
            });
            context.finish(
                work,
                window,
                cx,
                move |context, moved, window, cx| match moved {
                    Ok(moved) => {
                        context.show_moved(&from, &moved, window, cx);
                        context
                            .files
                            .update(cx, |files, cx| files.load_archived(cx));
                        context.open_file(moved.path, cx);
                    }
                    Err(error) => {
                        report_error(t!("noteCollections.actionFailed"), &error, window, cx);
                    }
                },
            );
        });
    }
}

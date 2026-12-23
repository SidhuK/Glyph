use std::path::PathBuf;

use glyph_core::api::{ImportConflictPolicy, SpaceImportResult, space_import_paths};
use gpui::{App, PathPromptOptions, PromptButton, PromptLevel, Task, Window};

use crate::{
    careful::careful,
    platform::{FilePicker, MARKDOWN, Pick},
    shell::ShellContext,
    t,
    ui::Toast,
};

fn show_import_error(error: &str, window: &mut Window, cx: &mut App) {
    tracing::error!(%error, "import failed");
    let title = t!("import.errorTitle");
    let answers = [PromptButton::ok("OK")];
    let shown = window.prompt(PromptLevel::Critical, &title, Some(error), &answers, cx);
    drop(cx.spawn(async move |_| shown.await));
}

impl ShellContext {
    pub fn import_files(&self, dir: &str, window: &mut Window, cx: &mut App) {
        let chosen = FilePicker {
            prompt: Some(t!("import.filesTitle")),
            pick: Pick::Files(MARKDOWN),
            folder: None,
            multiple: true,
        }
        .open(cx);
        self.import_chosen(dir, chosen, window, cx);
    }

    pub fn import_folder(&self, dir: &str, window: &mut Window, cx: &mut App) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t!("import.folderTitle")),
        });
        let chosen = cx.spawn(async move |_| match chosen.await {
            Ok(Ok(paths)) => Ok(paths.unwrap_or_default()),
            Ok(Err(error)) => Err(error.to_string()),
            Err(error) => Err(error.to_string()),
        });
        self.import_chosen(dir, chosen, window, cx);
    }

    fn import_chosen(
        &self,
        dir: &str,
        chosen: Task<Result<Vec<PathBuf>, String>>,
        window: &mut Window,
        cx: &mut App,
    ) {
        let dir = dir.to_owned();
        self.finish(
            chosen,
            window,
            cx,
            move |context, chosen, window, cx| match chosen {
                Ok(paths) => context.import_paths(paths, &dir, None, window, cx),
                Err(error) => show_import_error(&error, window, cx),
            },
        );
    }

    pub fn import_paths(
        &self,
        paths: Vec<PathBuf>,
        dir: &str,
        policy: Option<ImportConflictPolicy>,
        window: &mut Window,
        cx: &mut App,
    ) {
        if paths.is_empty() {
            return;
        }
        let target = dir.to_owned();
        let sources: Vec<String> = paths
            .iter()
            .map(|path| path.to_string_lossy().into_owned())
            .collect();
        let work = self.run(cx, {
            let target = target.clone();
            move |core, window| {
                careful(|| space_import_paths(core, window, sources, target, policy))
            }
        });
        self.finish(
            work,
            window,
            cx,
            move |context, result, window, cx| match result {
                Ok(SpaceImportResult::Conflicts { conflict_count }) => {
                    context.ask_about_conflicts(paths, target, conflict_count, window, cx);
                }
                Ok(SpaceImportResult::Imported {
                    imported_count,
                    markdown_paths,
                }) => {
                    let toast = match imported_count {
                        0 => Toast::info(t!("import.noneImported")),
                        count => Toast::success(t!("import.success", count = count)),
                    };
                    toast.show(window, cx);
                    context.files.update(cx, |files, cx| {
                        files.open_dirs(vec![target.clone()], cx);
                        files.reload(vec![target], cx);
                    });
                    if let [path] = markdown_paths.as_slice() {
                        context.open_file(path.clone(), cx);
                    }
                }
                Err(error) => show_import_error(&error, window, cx),
            },
        );
    }

    fn ask_about_conflicts(
        &self,
        paths: Vec<PathBuf>,
        dir: String,
        count: usize,
        window: &mut Window,
        cx: &mut App,
    ) {
        const POLICIES: [ImportConflictPolicy; 3] = [
            ImportConflictPolicy::KeepBoth,
            ImportConflictPolicy::Replace,
            ImportConflictPolicy::Skip,
        ];
        let answer = window.prompt(
            PromptLevel::Warning,
            &t!("import.conflictTitle"),
            Some(&t!("import.conflictMessage", count = count)),
            &[
                PromptButton::ok(t!("import.keepBoth")),
                PromptButton::new(t!("import.replace")),
                PromptButton::cancel(t!("import.skip")),
            ],
            cx,
        );
        let task = cx.spawn(async move |_| answer.await);
        self.finish(task, window, cx, move |context, answer, window, cx| {
            if let Some(policy) = answer.ok().and_then(|index| POLICIES.get(index)) {
                context.import_paths(paths, &dir, Some(*policy), window, cx);
            }
        });
    }
}

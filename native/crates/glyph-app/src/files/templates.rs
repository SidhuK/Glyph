use std::path::{Path, PathBuf};

use chrono::Local;
use futures::channel::oneshot;
use glyph_core::{
    api::{note_create_at, space_read_text, space_relativize_path},
    rel_path::{basename, is_markdown_path},
    templates::{
        TemplateContext, TemplateEntry, render_template, template_from_picked_file, templates_list,
    },
};
use gpui::{App, PathPromptOptions, Window};

use crate::{
    commands::{Command, RunCommand},
    shell::{ShellContext, show_space_error},
    t,
};

type Chosen = oneshot::Receiver<gpui::Result<Option<PathBuf>>>;

fn open_template_settings(window: &mut Window, cx: &mut App) {
    window.dispatch_action(Box::new(RunCommand(Command::OpenSpaceSettings)), cx);
}

fn first(paths: Option<Vec<PathBuf>>) -> Option<PathBuf> {
    paths.and_then(|paths| paths.into_iter().next())
}

impl ShellContext {
    pub(super) fn finish_prompt(
        &self,
        chosen: Chosen,
        window: &mut Window,
        cx: &mut App,
        done: impl FnOnce(&Self, PathBuf, &mut Window, &mut App) + 'static,
    ) {
        let task = cx.spawn(async move |_| chosen.await);
        self.finish(
            task,
            window,
            cx,
            |context, chosen, window, cx| match chosen {
                Ok(Ok(Some(path))) => done(context, path, window, cx),
                Ok(Ok(None)) => {}
                Ok(Err(error)) => show_space_error(error.to_string(), window, cx),
                Err(error) => show_space_error(error.to_string(), window, cx),
            },
        );
    }

    pub fn create_from_template(&self, dir: &str, window: &mut Window, cx: &mut App) {
        let Some(folder) = self.settings(cx).templates.folder.clone() else {
            show_space_error(t!("commandPalette.templateFolderRequired"), window, cx);
            return open_template_settings(window, cx);
        };
        let dir = dir.to_owned();
        let within = folder.clone();
        self.act(
            window,
            cx,
            move |core, window| templates_list(core, window, &within),
            move |context, templates, window, cx| {
                if templates.is_empty() {
                    show_space_error(t!("commandPalette.noTemplates"), window, cx);
                    return open_template_settings(window, cx);
                }
                context.pick_template(folder, dir, window, cx);
            },
        );
    }

    fn pick_template(&self, folder: String, dir: String, window: &mut Window, cx: &mut App) {
        let chosen = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("commandPalette.createFromTemplate")),
        });
        let task = cx.spawn(async move |_| chosen.await);
        self.finish(task, window, cx, move |context, chosen, window, cx| {
            let picked = match chosen {
                Ok(Ok(paths)) => first(paths),
                Ok(Err(error)) => return show_space_error(error.to_string(), window, cx),
                Err(error) => return show_space_error(error.to_string(), window, cx),
            };
            let Some(picked) = picked else {
                return;
            };
            context.act(
                window,
                cx,
                move |core, window| template_from_picked_file(core, window, &folder, &picked),
                move |context, template, window, cx| match template {
                    Some(template) => context.use_template(template, &dir, window, cx),
                    None => {
                        let error = t!("commandPalette.templateSelectionInvalid");
                        show_space_error(error, window, cx);
                    }
                },
            );
        });
    }

    pub fn use_template(
        &self,
        template: TemplateEntry,
        dir: &str,
        window: &mut Window,
        cx: &mut App,
    ) {
        let name = basename(&template.rel_path);
        let chosen = cx.prompt_for_new_path(&self.absolute(dir), Some(name));
        let dir = dir.to_owned();
        self.finish_prompt(chosen, window, cx, move |context, picked, window, cx| {
            let space = context.space.clone();
            context.act(
                window,
                cx,
                move |core, window| {
                    let path = destination(core, window, &picked, &dir)?;
                    let text = space_read_text(core, window, template.rel_path)?.text;
                    let place = TemplateContext {
                        destination_path: &path,
                        space_root_path: Some(&space),
                        date: Local::now(),
                    };
                    note_create_at(core, window, &path, &render_template(&text, &place))
                },
                |context, path, _, cx| context.show_created(&path, true, false, cx),
            );
        });
    }
}

fn destination(
    core: &glyph_core::Core,
    window: &str,
    picked: &Path,
    dir: &str,
) -> Result<String, String> {
    let picked = picked.to_string_lossy().into_owned();
    let mut path = space_relativize_path(core, window, picked)?;
    if !is_markdown_path(&path) {
        path.push_str(".md");
    }
    if !dir.is_empty() && !glyph_core::rel_path::is_same_or_inside(&path, dir) {
        return Err(t!("fileTree.chooseInsideFolder", folder = dir).to_string());
    }
    Ok(path)
}

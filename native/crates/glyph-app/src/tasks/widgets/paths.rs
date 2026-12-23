use std::rc::Rc;

use glyph_core::api::{FsEntry, space_list_dir, space_list_markdown_files};
use gpui::{Context, SharedString, Task};

use crate::shell::ShellContext;

const LIMIT: u32 = 5000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PathKind {
    Notes,
    Folders,
}

#[derive(Default)]
struct Listed {
    paths: Rc<Vec<String>>,
    load: Option<Task<()>>,
}

pub struct SpacePaths {
    context: ShellContext,
    notes: Listed,
    folders: Listed,
    error: Option<SharedString>,
}

impl SpacePaths {
    pub fn new(context: &ShellContext) -> Self {
        Self {
            context: context.clone(),
            notes: Listed::default(),
            folders: Listed::default(),
            error: None,
        }
    }

    fn listed(&self, kind: PathKind) -> &Listed {
        match kind {
            PathKind::Notes => &self.notes,
            PathKind::Folders => &self.folders,
        }
    }

    fn listed_mut(&mut self, kind: PathKind) -> &mut Listed {
        match kind {
            PathKind::Notes => &mut self.notes,
            PathKind::Folders => &mut self.folders,
        }
    }

    pub fn paths(&self, kind: PathKind) -> &Rc<Vec<String>> {
        &self.listed(kind).paths
    }

    pub fn is_loading(&self, kind: PathKind) -> bool {
        self.listed(kind).load.is_some()
    }

    pub fn error(&self) -> Option<&SharedString> {
        self.error.as_ref()
    }

    pub fn load(&mut self, kind: PathKind, cx: &mut Context<Self>) {
        let listed = self.context.run(cx, move |core, window| {
            let entries: Vec<FsEntry> = match kind {
                PathKind::Notes => {
                    space_list_markdown_files(core, window, None, Some(true), Some(LIMIT))?
                }
                PathKind::Folders => {
                    space_list_dir(core, window, None, Some(true), Some(true), Some(LIMIT))?
                }
            };
            let mut paths: Vec<String> = entries.into_iter().map(|entry| entry.rel_path).collect();
            paths.sort_by_cached_key(|path| path.to_lowercase());
            Ok::<_, String>(paths)
        });
        let load = cx.spawn(async move |paths, cx| {
            let listed = listed.await;
            let shown = paths.update(cx, |paths, cx| {
                paths.listed_mut(kind).load = None;
                match listed {
                    Ok(found) => {
                        paths.error = None;
                        paths.listed_mut(kind).paths = Rc::new(found);
                    }
                    Err(error) => {
                        tracing::error!(%error, "the files of the space could not be listed");
                        paths.error = Some(error.into());
                    }
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the tasks closed before the files were listed");
            }
        });
        self.listed_mut(kind).load = Some(load);
    }
}

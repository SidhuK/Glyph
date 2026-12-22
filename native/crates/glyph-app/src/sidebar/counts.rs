use glyph_core::api::all_docs_count;
use gpui::{Context, SharedString, Subscription, Task};

use crate::{
    app,
    shell::{Section, ShellContext, ShellSettings, SpaceAccess, SpaceEvent},
};

const LABEL_LIMIT: u32 = 2000;

pub(super) struct NoteCounts {
    access: SpaceAccess,
    folder: Option<String>,
    all: Option<u32>,
    inbox: Option<u32>,
    _load: Option<Task<()>>,
    _changes: [Subscription; 2],
}

impl NoteCounts {
    pub fn new(context: &ShellContext, cx: &mut Context<Self>) -> Self {
        let mut counts = Self {
            access: context.access(),
            folder: app::settings(cx).note_creation.default_folder.clone(),
            all: None,
            inbox: None,
            _load: None,
            _changes: [
                cx.subscribe(&context.changes, |counts, _, event, cx| match event {
                    SpaceEvent::Changed(_) | SpaceEvent::Indexed => counts.load(cx),
                }),
                cx.observe_global::<ShellSettings>(|counts, cx| {
                    let folder = &app::settings(cx).note_creation.default_folder;
                    if *folder != counts.folder {
                        counts.folder.clone_from(folder);
                        counts.load(cx);
                    }
                }),
            ],
        };
        counts.load(cx);
        counts
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let folder = self.folder.clone().filter(|folder| !folder.is_empty());
        let counted = self.access.run(cx, move |core, window| {
            let count = |folder| all_docs_count(core, window, folder, None, None, None, None);
            let inbox = folder.map(|folder| count(Some(folder))).transpose()?;
            Ok::<_, String>((count(None)?, inbox))
        });
        self._load = Some(cx.spawn(async move |counts, cx| {
            let counted = counted.await;
            let shown = counts.update(cx, |counts, cx| {
                match counted {
                    Ok((all, inbox)) => (counts.all, counts.inbox) = (Some(all), inbox),
                    Err(error) => tracing::warn!(%error, "notes could not be counted"),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the space closed before its notes were counted");
            }
        }));
    }

    pub fn label(&self, section: Section) -> Option<SharedString> {
        let count = match section {
            Section::AllNotes => self.all,
            Section::Inbox => self.inbox,
            _ => return None,
        };
        count_label(count.unwrap_or_default())
    }
}

fn count_label(count: u32) -> Option<SharedString> {
    match count {
        0 => None,
        count if count > LABEL_LIMIT => Some(format!("{LABEL_LIMIT}+").into()),
        count => Some(count.to_string().into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn large_counts_are_cut() {
        assert_eq!(count_label(0), None);
        assert_eq!(count_label(12).as_deref(), Some("12"));
        assert_eq!(count_label(LABEL_LIMIT + 1).as_deref(), Some("2000+"));
    }
}

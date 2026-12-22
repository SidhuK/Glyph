mod browser;
mod header;
mod outcome;
mod row;
mod thumbs;

use std::sync::Arc;

use glyph_core::{
    api::{
        AttachmentEntry, AttachmentTrashResult, space_scan_attachments,
        space_trash_unused_attachments,
    },
    attachment_filters::{AttachmentFilters, AttachmentTotals, format_bytes},
};
use gpui::{
    AppContext as _, Context, Entity, SharedString, Subscription, Task, UniformListScrollHandle,
    Window,
};

use self::thumbs::Thumbs;
use crate::{
    app::core,
    databases::app_language,
    settings::pane::Pane,
    t,
    ui::{ConfirmDialog, InputEvent, InputState},
};

const LISTED_NAMES: usize = 5;

fn text(key: &str) -> SharedString {
    t!(&format!("settings.general:attachments.{key}"))
}

pub(super) struct AttachmentsPane {
    pane: Pane,
    entries: Option<Arc<Vec<AttachmentEntry>>>,
    filters: AttachmentFilters,
    search: Entity<InputState>,
    thumbs: Entity<Thumbs>,
    scroll: UniformListScrollHandle,
    outcome: Option<AttachmentTrashResult>,
    error: Option<SharedString>,
    scanning: Option<Task<()>>,
    trashing: Option<Task<()>>,
    _changes: [Subscription; 3],
}

impl AttachmentsPane {
    pub fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(text("searchPlaceholder")));
        let typing = cx.subscribe(&search, |attachments, search, event, cx| {
            if matches!(event, InputEvent::Change) {
                attachments.filters.query = search.read(cx).value().to_string();
                cx.notify();
            }
        });
        let thumbs = cx.new(|_| Thumbs::default());
        let released = cx.on_release(|attachments, cx| {
            attachments
                .thumbs
                .update(cx, |thumbs, cx| thumbs.release(cx));
        });
        let drawn = cx.observe(&thumbs, |_, _, cx| cx.notify());
        let mut attachments = Self {
            pane,
            entries: None,
            filters: AttachmentFilters::default(),
            search,
            thumbs,
            scroll: UniformListScrollHandle::default(),
            outcome: None,
            error: None,
            scanning: None,
            trashing: None,
            _changes: [typing, released, drawn],
        };
        attachments.scan(cx);
        attachments
    }

    fn entries(&self) -> &[AttachmentEntry] {
        self.entries.as_ref().map_or(&[], |entries| entries)
    }

    fn fail(&mut self, error: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.error = Some(error.into());
        cx.notify();
    }

    fn scan(&mut self, cx: &mut Context<Self>) {
        if self.pane.context.is_none() {
            return;
        }
        self.error = None;
        let (core, window) = (core(cx).clone(), self.pane.window_label());
        let scanned = cx.background_spawn(async move { space_scan_attachments(&core, &window) });
        self.scanning = Some(cx.spawn(async move |attachments, cx| {
            let scanned = scanned.await;
            let shown = attachments.update(cx, |attachments, cx| {
                attachments.scanning = None;
                match scanned {
                    Ok(scan) => attachments.entries = Some(Arc::new(scan.attachments)),
                    Err(error) => attachments.fail(error, cx),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed during an attachment scan");
            }
        }));
        cx.notify();
    }

    fn confirm_trash(&self, window: &mut Window, cx: &mut Context<Self>) {
        let selected = self.filters.selected(self.entries());
        let bytes = AttachmentTotals::of(selected.iter().copied()).bytes;
        let names = selected.iter().take(LISTED_NAMES);
        let mut names: Vec<_> = names.map(|entry| entry.name.clone()).collect();
        let hidden = selected.len() - names.len();
        if hidden > 0 {
            let more = t!("settings.general:attachments.confirm.more", count = hidden);
            names.push(more.to_string());
        }
        let size = format_bytes(bytes, app_language());
        let description = t!(
            "settings.general:attachments.confirm.description",
            size = size
        );
        let title = t!(
            "settings.general:attachments.confirm.title",
            count = selected.len()
        );
        let paths = selected.iter().map(|entry| entry.rel_path.clone());
        let paths: Vec<_> = paths.collect();
        let attachments = cx.entity();
        ConfirmDialog {
            title,
            description: format!("{description}\n\n{}", names.join("\n")).into(),
            confirm: text("confirm.action"),
            destructive: true,
        }
        .open(window, cx, move |_, cx| {
            let paths = paths.clone();
            attachments.update(cx, |attachments, cx| attachments.trash(paths, cx));
        });
    }

    fn trash(&mut self, paths: Vec<String>, cx: &mut Context<Self>) {
        self.error = None;
        self.outcome = None;
        let (core, window) = (core(cx).clone(), self.pane.window_label());
        let trashed = cx
            .background_spawn(async move { space_trash_unused_attachments(&core, &window, paths) });
        self.trashing = Some(cx.spawn(async move |attachments, cx| {
            let trashed = trashed.await;
            let shown = attachments.update(cx, |attachments, cx| {
                attachments.trashing = None;
                attachments.scan(cx);
                match trashed {
                    Ok(outcome) => {
                        attachments.outcome = Some(outcome);
                        attachments.filters.clear_selection();
                    }
                    Err(error) => attachments.fail(error, cx),
                }
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed while attachments were moved");
            }
        }));
        cx.notify();
    }
}

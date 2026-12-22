use std::time::Duration;

use glyph_core::{
    api::DatabaseSource, databases::views::collection_folder_path, rel_path::parent_dir,
    space_changes::SpaceRefresh,
};
use gpui::Context;

use super::{Collections, signal::CollectionChanged};

const REFRESH_DELAY: Duration = Duration::from_millis(200);
const FOLDER_SOURCE: &str = "folder";

fn touches_folder(path: &str, source: &DatabaseSource) -> bool {
    let folder = collection_folder_path(&source.value);
    if folder.is_empty() || path == folder || folder.starts_with(&format!("{path}/")) {
        return true;
    }
    let inside = path.starts_with(&format!("{folder}/"));
    inside && (source.recursive || parent_dir(path) == folder)
}

impl Collections {
    pub(super) fn is_changed_by(&self, refresh: &SpaceRefresh) -> bool {
        let Some(active) = &self.active else {
            return refresh.reload_all;
        };
        let source = &active.document.database.source;
        refresh.reload_all
            || source.kind != FOLDER_SOURCE
            || refresh
                .written
                .iter()
                .chain(&refresh.removed)
                .any(|path| touches_folder(path, source))
    }

    pub(super) fn follow_other(&mut self, change: &CollectionChanged, cx: &mut Context<Self>) {
        if change.space == self.context.space && change.source != cx.entity_id() {
            self.refresh_soon(cx);
        }
    }

    pub(super) fn refresh_soon(&mut self, cx: &mut Context<Self>) {
        self.refresh = Some(cx.spawn(async move |collections, cx| {
            cx.background_executor().timer(REFRESH_DELAY).await;
            let marked = collections.update(cx, |collections, cx| {
                collections.is_stale = true;
                cx.notify();
            });
            if let Err(error) = marked {
                tracing::debug!(%error, "the collection closed before it was refreshed");
            }
        }));
    }

    pub fn refresh_if_stale(&mut self, cx: &mut Context<Self>) {
        if self.is_stale {
            self.reload(cx);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_collection_follows_only_its_own_notes() {
        let source = |recursive| DatabaseSource {
            kind: FOLDER_SOURCE.to_owned(),
            value: "Work/Plans".to_owned(),
            recursive,
        };
        assert!(touches_folder("Work/Plans/a.md", &source(false)));
        assert!(touches_folder("Work", &source(false)));
        assert!(!touches_folder("Work/Plans/Old/a.md", &source(false)));
        assert!(touches_folder("Work/Plans/Old/a.md", &source(true)));
        assert!(!touches_folder("Work/Plans 2/a.md", &source(true)));
    }
}

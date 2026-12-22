use glyph_core::{
    api::recent_files_list,
    rel_path::{display_folder_from_path, display_name_from_path},
};
use gpui::{AnyElement, App, Context, IntoElement, Render, Subscription, Window};

use super::{SidebarEmptyState, list_row::ListRow, pane::list_pane};
use crate::{assets::IconName, files::file_glyph, shell::ShellContext, t, theme::ActiveTheme as _};

const RECENT_LIMIT: usize = 10;

fn file_rows(context: &ShellContext, paths: &[String], cx: &App) -> Vec<AnyElement> {
    let open = context.open_path(cx);
    paths
        .iter()
        .map(|path| {
            let (icon, color) = file_glyph(path, cx.theme());
            let folder = display_folder_from_path(path);
            let (context, target) = (context.clone(), path.clone());
            ListRow::new(
                gpui::SharedString::from(path.clone()),
                icon,
                display_name_from_path(path),
                move |_, _, cx| context.open_file(target.clone(), cx),
            )
            .icon_color(color)
            .detail((!folder.is_empty()).then(|| folder.into()))
            .title(path.clone())
            .active(open.as_deref() == Some(path))
            .into_any_element()
        })
        .collect()
}

pub(super) struct PinnedPane {
    context: ShellContext,
    _changes: [Subscription; 2],
}

impl PinnedPane {
    pub fn new(context: ShellContext, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: [
                cx.observe(&context.files, |_, _, cx| cx.notify()),
                cx.observe(&context.navigation, |_, _, cx| cx.notify()),
            ],
            context,
        }
    }
}

impl Render for PinnedPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.context.files.read(cx);
        let pinned: Vec<String> = files
            .pinned()
            .iter()
            .filter(|path| !files.is_archived(path))
            .cloned()
            .collect();
        if pinned.is_empty() {
            return SidebarEmptyState::new(IconName::PinIcon, t!("sidebar.noPinnedFiles"))
                .hint(t!(
                    "sidebar.pinnedFilesHint",
                    action = t!("fileTree.pinFile")
                ))
                .into_any_element();
        }
        list_pane("pinned-files", file_rows(&self.context, &pinned, cx)).into_any_element()
    }
}

pub(super) struct RecentsPane {
    context: ShellContext,
    _changes: [Subscription; 2],
}

impl RecentsPane {
    pub fn new(context: ShellContext, cx: &mut Context<Self>) -> Self {
        Self {
            _changes: [
                cx.observe(&context.files, |_, _, cx| cx.notify()),
                cx.observe(&context.navigation, |_, _, cx| cx.notify()),
            ],
            context,
        }
    }
}

impl Render for RecentsPane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let files = self.context.files.read(cx);
        let paths: Vec<String> = recent_files_list(&self.context.core)
            .into_iter()
            .filter(|file| file.space_path == self.context.space.as_ref())
            .filter(|file| !files.is_archived(&file.path))
            .take(RECENT_LIMIT)
            .map(|file| file.path)
            .collect();
        if paths.is_empty() {
            return SidebarEmptyState::new(IconName::HistoryIcon, t!("sidebar.noRecentFiles"))
                .into_any_element();
        }
        list_pane("recent-files", file_rows(&self.context, &paths, cx)).into_any_element()
    }
}

use glyph_core::{
    dates::localized::format_count,
    settings::{FileTreeSortMode, FolioDetail, app_settings::FOLIO_SORT_MODE},
};
use gpui::{Anchor, App, Context, IntoElement, RenderOnce, Window, prelude::*, px};
use gpui_base::Selectable;

use super::pane::FolioPane;
use crate::{
    app::save_setting,
    assets::IconName,
    i18n::app_language,
    shell::ListHeader,
    sidebar::{sort_choices, sort_label},
    t,
    theme::{
        ActiveTheme as _,
        motion::{Curve, FAST},
    },
    ui::{DropdownMenu, Icon, IconButton, Menu, Pressable, animate},
};

const BUTTON: f32 = 28.;

fn field_label(sort: FileTreeSortMode) -> gpui::SharedString {
    match sort {
        FileTreeSortMode::NameAsc | FileTreeSortMode::NameDesc => t!("folio.sortBy.name"),
        FileTreeSortMode::CreatedAsc | FileTreeSortMode::CreatedDesc => {
            t!("folio.sortBy.created")
        }
        FileTreeSortMode::ModifiedAsc | FileTreeSortMode::ModifiedDesc => {
            t!("folio.sortBy.modified")
        }
    }
}

#[derive(IntoElement)]
struct SortButton {
    sort: FileTreeSortMode,
    is_open: bool,
}

impl Selectable for SortButton {
    fn selected(mut self, is_open: bool) -> Self {
        self.is_open = is_open;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl RenderOnce for SortButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let target = if self.is_open { 0.5 } else { 0. };
        let turn = animate("sort-arrow", target, (FAST, Curve::Ease), window, cx);
        let theme = cx.theme();
        let (colors, scale) = (theme.colors, theme.scale);
        Pressable::new("folio-sort")
            .selector("folio-sort")
            .selected(self.is_open)
            .h(px(BUTTON))
            .px(px(7.))
            .gap(px(4.))
            .text_size(scale.text.sm)
            .text_color(colors.text_secondary)
            .hover_fill(colors.bg_hover)
            .hover_ink(colors.text_primary)
            .hint(format!(
                "{}: {}",
                t!("sidebar.sortNotes"),
                sort_label(self.sort)
            ))
            .child(field_label(self.sort))
            .child(
                Icon::new(IconName::ArrowDown01Icon)
                    .size(scale.icon.xs)
                    .turn(turn),
            )
    }
}

impl FolioPane {
    fn render_sort(&self, cx: &Context<Self>) -> impl IntoElement + use<> {
        let sort = self.context.settings(cx).ui.folio_sort_mode;
        let trigger = SortButton {
            sort,
            is_open: false,
        };
        DropdownMenu::new("folio-sort-menu", trigger, move |_, _| {
            sort_choices(Menu::new().quiet_icons(), sort, |sort, window, cx| {
                let failed = t!("native:folio.sortFailed");
                save_setting(&FOLIO_SORT_MODE, sort, failed, window, cx);
            })
        })
        .anchor(Anchor::TopRight)
    }

    pub(super) fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let folder = self.source.new_note_folder();
        let hint = match folder.is_empty() {
            true => t!("sidebar.newNoteInRoot"),
            false => t!("sidebar.newNoteInFolder", folder = folder),
        };
        let theme = cx.theme();
        let new_note = IconButton::new("folio-new-note", IconName::Edit04Icon)
            .size(px(BUTTON))
            .icon_size(theme.scale.icon.md)
            .color(theme.colors.text_secondary)
            .hint(hint)
            .on_click(cx.listener(|pane, _, window, cx| pane.create_note(window, cx)));
        let shows_count = self.is_read() && self.shows(FolioDetail::NoteCount, cx);
        let count = shows_count.then_some(self.rows.items.count).flatten();
        let count = count.map(|count| format_count(u64::from(count), app_language()));
        ListHeader::new(self.source.title(), &self.context)
            .map(|header| match count {
                Some(count) => header.count(count),
                None => header,
            })
            .action(self.render_sort(cx))
            .action(new_note)
    }
}

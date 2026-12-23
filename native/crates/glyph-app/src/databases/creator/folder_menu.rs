use std::rc::Rc;

use gpui::{
    Anchor, App, IntoElement, RenderOnce, Role, SharedString, Window, div, prelude::*, px,
    uniform_list,
};

use super::folders::{CollectionFolder, folder_label};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, ring},
    ui::{
        FloatingSurface, FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _, Selectable,
        popover,
    },
};

const WIDTH: f32 = 230.;
const MENU_WIDTH: f32 = 280.;
const ROW_HEIGHT: f32 = 28.;
const MAX_HEIGHT: f32 = 288.;

type PickHandler = Rc<dyn Fn(String, &mut App)>;

#[derive(IntoElement)]
pub struct FolderMenu {
    folders: Rc<Vec<CollectionFolder>>,
    value: String,
    space: SharedString,
    on_pick: PickHandler,
}

impl FolderMenu {
    pub fn new(
        folders: Rc<Vec<CollectionFolder>>,
        value: String,
        space: SharedString,
        on_pick: impl Fn(String, &mut App) + 'static,
    ) -> Self {
        Self {
            folders,
            value,
            space,
            on_pick: Rc::new(on_pick),
        }
    }
}

#[derive(IntoElement)]
struct Trigger {
    label: SharedString,
    is_open: bool,
}

impl Selectable for Trigger {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl RenderOnce for Trigger {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let border = match self.is_open {
            true => colors.border_strong,
            false => colors.border_default,
        };
        div()
            .id("collection-folder-trigger")
            .flex()
            .w(px(WIDTH))
            .h(px(32.))
            .items_center()
            .gap(px(8.))
            .px(px(10.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(border)
            .bg(colors.bg_primary)
            .text_size(theme.scale.text.sm)
            .text_color(colors.text_secondary)
            .hover(move |style| style.border_color(colors.border_strong))
            .tab_index(0)
            .focus_visible(move |mut style| {
                style.box_shadow = Some(vec![ring(3., colors.state_selected)]);
                style.border_color(colors.interactive_accent)
            })
            .child(Icon::new(IconName::Folder01Icon).size(theme.scale.icon.sm))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(colors.text_primary)
                    .child(self.label),
            )
            .child(
                Icon::new(IconName::ArrowDown01Icon)
                    .size(theme.scale.icon.sm)
                    .color(colors.text_tertiary),
            )
    }
}

fn folder_row(
    folder: &CollectionFolder,
    index: usize,
    selected: bool,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let colors = theme.colors;
    div()
        .id(index)
        .named(Role::ListBoxOption, folder_label(&folder.path))
        .aria_selected(selected)
        .tab_index(0)
        .inner_focus_ring(cx)
        .flex()
        .w_full()
        .h(px(ROW_HEIGHT))
        .items_center()
        .gap(px(8.))
        .px(px(8.))
        .rounded(theme.radius.md)
        .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
        .child(
            Icon::new(IconName::Folder01Icon)
                .size(theme.scale.icon.md)
                .color(colors.text_secondary),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .truncate()
                .child(folder_label(&folder.path)),
        )
        .child(
            div()
                .flex_none()
                .text_color(colors.text_tertiary)
                .child(folder.note_count.to_string()),
        )
        .child(
            div()
                .flex_none()
                .size(theme.scale.icon.md)
                .when(selected, |mark| {
                    mark.child(Icon::new(IconName::Tick02Icon).color(colors.text_primary))
                }),
        )
}

impl RenderOnce for FolderMenu {
    fn render(self, _: &mut Window, _: &mut App) -> impl IntoElement {
        let trigger = Trigger {
            label: folder_label(&self.value).into(),
            is_open: false,
        };
        let (folders, value, space, on_pick) = (self.folders, self.value, self.space, self.on_pick);
        popover("collection-folder")
            .anchor(Anchor::BottomLeft)
            .trigger(trigger)
            .content(move |_, _, cx| {
                let popover = cx.entity();
                let theme = cx.theme();
                let label = div()
                    .px(px(8.))
                    .pt(px(4.))
                    .pb(px(4.))
                    .text_size(theme.scale.text.xs)
                    .text_color(theme.colors.text_tertiary)
                    .child(t!("collections.creator.foldersIn", space = space));
                let height = px((folders.len() as f32 * ROW_HEIGHT).min(MAX_HEIGHT));
                let (rows, value, on_pick) = (folders.clone(), value.clone(), on_pick.clone());
                let list = uniform_list("folders", folders.len(), move |range, _, cx| {
                    range
                        .map(|index| {
                            let folder = &rows[index];
                            let (path, popover) = (folder.path.clone(), popover.clone());
                            let on_pick = on_pick.clone();
                            folder_row(folder, index, folder.path == value, cx).on_click(
                                move |_, window, cx| {
                                    on_pick(path.clone(), cx);
                                    popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                                },
                            )
                        })
                        .collect()
                });
                FloatingSurface::new()
                    .w(px(MENU_WIDTH))
                    .p(px(4.))
                    .child(label)
                    .child(list.h(height))
            })
    }
}

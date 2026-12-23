use glyph_core::rel_path::{is_excalidraw_path, split_editable_file_name};
use gpui::{
    AnimationExt as _, AnyElement, App, Context, FontWeight, Hsla, IntoElement, MouseButton,
    Pixels, Role, SharedString, div, prelude::*, px, relative,
};

use super::{
    FileTree,
    drag::ARM_DELAY,
    row::{ROW_INSET, RowContext, indent},
};
use crate::{
    assets::IconName,
    files::{DROP_FLASH, TreeRow},
    t,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
    },
    ui::{FocusRing as _, Hinted as _, Icon, TaskProgress},
};

impl FileTree {
    pub(super) fn render_dir_actions(
        &self,
        path: &SharedString,
        label: &str,
        context: &RowContext,
        cx: &mut Context<Self>,
    ) -> Vec<AnyElement> {
        let theme = cx.theme();
        let colors = theme.colors;
        let (radius, icon) = (theme.radius.sm, theme.scale.icon.sm);
        let count = self.context.files.read(cx).folder_count(path);
        let action = |id: &'static str, name: IconName| {
            div()
                .id(id)
                .flex()
                .size(px(22.))
                .items_center()
                .justify_center()
                .rounded(radius)
                .text_color(colors.text_tertiary)
                .opacity(0.)
                .group_hover("tree-row", |style| style.opacity(1.))
                .role(Role::Button)
                .tab_index(0)
                .revealing_focus_ring(cx)
                .hover(move |style| style.text_color(colors.text_primary))
                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                .child(Icon::new(name).size(icon))
        };
        let (add, enter) = (path.clone(), path.clone());
        let actions = div()
            .flex()
            .flex_none()
            .gap(px(2.))
            .child(
                action("add", IconName::Add)
                    .hinted(t!("fileTree.addFileTo", name = label))
                    .on_click(cx.listener(move |tree, _, window, cx| {
                        cx.stop_propagation();
                        tree.context.create_note(&add, None, false, window, cx);
                    })),
            )
            .child(
                action("enter", IconName::ArrowRight02Icon)
                    .hinted(t!("fileTree.openItem", name = label))
                    .on_click(cx.listener(move |tree, _, _, cx| {
                        cx.stop_propagation();
                        tree.enter_dir(enter.clone(), cx);
                    })),
            )
            .into_any_element();
        let count = count.map(|count| {
            div()
                .flex()
                .flex_none()
                .min_w(px(18.))
                .justify_end()
                .text_size(theme.scale.text.xs2)
                .font_weight(FontWeight::MEDIUM)
                .text_color(colors.text_tertiary)
                .when(!context.shows_counts, |count| {
                    count
                        .invisible()
                        .group_hover("tree-row", |style| style.visible())
                })
                .child(count.to_string())
                .into_any_element()
        });
        [Some(actions), count].into_iter().flatten().collect()
    }

    pub(super) fn render_file_marks(
        &self,
        row: &TreeRow,
        tone: Option<Hsla>,
        cx: &App,
    ) -> Vec<AnyElement> {
        let files = self.context.files.read(cx);
        let theme = cx.theme();
        let small = theme.scale.icon.sm;
        let quiet = theme.colors.text_tertiary;
        let accent = theme.colors.interactive_accent;
        let mut marks = Vec::new();
        if let Some((completed, total)) = files.task_progress(row.path()) {
            marks.push(TaskProgress::new(completed, total).into_any_element());
        }
        let extension = split_editable_file_name(&row.entry.name).1;
        if is_excalidraw_path(row.path()) {
            let icon = Icon::new(IconName::PaintBoardIcon).size(small).color(quiet);
            marks.push(icon.into_any_element());
        } else if !row.entry.is_markdown && extension.len() > 1 {
            marks.push(extension_badge(&extension[1..], tone, cx));
        }
        if files.is_pinned(row.path()) {
            let icon = Icon::new(IconName::PinFilledIcon).size(small).color(accent);
            marks.push(icon.into_any_element());
        }
        marks
    }
}

pub(super) fn display_label(row: &TreeRow) -> SharedString {
    let name = row.entry.name.trim();
    if row.is_dir() {
        return if name.is_empty() {
            t!("collections.creator.newFolder")
        } else {
            name.to_owned().into()
        };
    }
    let stem = split_editable_file_name(name).0.trim();
    if stem.is_empty() {
        t!("tabs.untitled")
    } else {
        stem.to_owned().into()
    }
}

pub(super) fn guides(depth: usize, cx: &App) -> Vec<impl IntoElement + use<>> {
    let color = cx.theme().colors.border_default;
    (0..depth)
        .map(|level| {
            div()
                .absolute()
                .top_0()
                .bottom_0()
                .left(px(ROW_INSET + 9. + 7.5) + indent(level, cx))
                .w(px(1.))
                .bg(color)
        })
        .collect()
}

pub fn extension_badge(extension: &str, tone: Option<Hsla>, cx: &App) -> AnyElement {
    let theme = cx.theme();
    let colors = theme.colors;
    let (background, border, text) = match tone {
        Some(tone) => (
            mix(tone, 10., colors.bg_hover),
            fade(tone, 22.),
            mix(tone, 66., colors.text_primary),
        ),
        None => (
            fade(colors.bg_secondary, 72.),
            fade(colors.border_default, 72.),
            colors.text_tertiary,
        ),
    };
    div()
        .flex()
        .flex_none()
        .min_h(px(16.))
        .items_center()
        .px(px(4.))
        .rounded(theme.radius.sm)
        .border_1()
        .border_color(border)
        .bg(background)
        .text_size(theme.scale.text.xs)
        .line_height(relative(1.))
        .font_weight(FontWeight::MEDIUM)
        .text_color(text)
        .child(extension.to_owned())
        .into_any_element()
}

pub(super) fn arming_line(accent: Hsla) -> impl IntoElement {
    div()
        .absolute()
        .bottom(px(1.))
        .left(px(8.))
        .right(px(8.))
        .h(px(1.5))
        .child(div().h_full().rounded_full().bg(accent).with_animation(
            "arming",
            gpui::Animation::new(ARM_DELAY),
            |line, progress| line.w(relative(progress)),
        ))
}

pub(super) fn drop_flash(accent: Hsla, radius: Pixels) -> impl IntoElement {
    div()
        .absolute()
        .inset_0()
        .rounded(radius)
        .bg(fade(accent, 24.))
        .with_animation(
            "drop-flash",
            gpui::Animation::new(DROP_FLASH).with_easing(gpui::ease_out_quint()),
            |flash, progress| flash.opacity(1. - progress),
        )
}

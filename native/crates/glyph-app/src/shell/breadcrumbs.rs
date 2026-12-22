use gpui::{Context, FontWeight, IntoElement, SharedString, div, prelude::*, px};

use super::Shell;
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{Button, ButtonVariant, DropdownMenu, Icon, Menu, MenuItem, WindowDrag as _},
};

const FULL_PATH_LIMIT: usize = 4;
const TRAILING_PARTS: usize = 2;
const FOLDER_WIDTH: f32 = 160.;
const FILE_WIDTH: f32 = 280.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Part {
    pub label: SharedString,
    pub path: SharedString,
}

#[derive(Debug, PartialEq, Eq)]
pub(super) struct Trail {
    pub start: Vec<Part>,
    pub hidden: Vec<Part>,
    pub end: Vec<Part>,
}

pub fn display_name(file_name: &str) -> &str {
    match file_name.rsplit_once('.') {
        Some((stem, _)) if !stem.is_empty() => stem,
        _ => file_name,
    }
}

impl Trail {
    pub fn new(path: &str) -> Self {
        let segments: Vec<&str> = path.split('/').filter(|part| !part.is_empty()).collect();
        let mut parts: Vec<Part> = segments
            .iter()
            .enumerate()
            .map(|(index, segment)| {
                let is_file = index + 1 == segments.len();
                let label = if is_file {
                    display_name(segment)
                } else {
                    segment
                };
                Part {
                    label: label.to_owned().into(),
                    path: segments[..=index].join("/").into(),
                }
            })
            .collect();
        if parts.len() <= FULL_PATH_LIMIT {
            return Self {
                start: Vec::new(),
                hidden: Vec::new(),
                end: parts,
            };
        }
        let end = parts.split_off(parts.len() - TRAILING_PARTS);
        let hidden = parts.split_off(1);
        Self {
            start: parts,
            hidden,
            end,
        }
    }
}

impl Shell {
    pub(super) fn render_breadcrumbs(
        &self,
        path: &SharedString,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let trail = Trail::new(path);
        let mut items = Vec::new();
        let last = trail.end.len() - 1;
        for part in trail.start {
            items.push(self.render_part(part, false, cx).into_any_element());
        }
        if !trail.hidden.is_empty() {
            items.push(self.render_hidden(trail.hidden, cx).into_any_element());
        }
        for (index, part) in trail.end.into_iter().enumerate() {
            items.push(self.render_part(part, index == last, cx).into_any_element());
        }
        let theme = cx.theme();
        let separator = || {
            Icon::new(IconName::ArrowRight01Icon)
                .size(theme.scale.icon.xs)
                .color(theme.colors.text_tertiary)
        };
        let items = items.into_iter().enumerate().flat_map(|(index, item)| {
            let separator = (index > 0).then(|| {
                div()
                    .flex()
                    .flex_none()
                    .w(px(18.))
                    .justify_center()
                    .child(separator())
                    .into_any_element()
            });
            separator.into_iter().chain([item])
        });
        div()
            .flex()
            .min_w_0()
            .items_center()
            .overflow_hidden()
            .text_size(theme.scale.text.sm)
            .children(items.collect::<Vec<_>>())
    }

    fn render_part(
        &self,
        part: Part,
        current: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let folder = part.path.clone();
        div()
            .id(part.path.clone())
            .flex()
            .h(px(28.))
            .min_w_0()
            .items_center()
            .px(px(7.))
            .rounded(theme.radius.md)
            .max_w(px(if current { FILE_WIDTH } else { FOLDER_WIDTH }))
            .child(div().min_w_0().truncate().child(part.label))
            .hover(move |style| style.bg(colors.bg_hover).text_color(colors.text_primary))
            .map(|item| {
                if current {
                    return item
                        .flex_none()
                        .text_color(colors.text_primary)
                        .font_weight(FontWeight::MEDIUM);
                }
                item.keeps_window_still()
                    .text_color(colors.text_tertiary)
                    .cursor_pointer()
                    .on_click(cx.listener(move |shell, _, _, cx| {
                        shell.reveal_folder(folder.clone(), cx);
                    }))
            })
    }

    fn render_hidden(&self, parts: Vec<Part>, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let shell = cx.entity();
        DropdownMenu::new(
            "hidden-breadcrumbs",
            Button::new("hidden-breadcrumbs-trigger", "…")
                .variant(ButtonVariant::Ghost)
                .hint(t!("breadcrumbs.showHidden")),
            move |_, _| {
                Menu::new().items(parts.iter().map(|part| {
                    let (shell, folder) = (shell.clone(), part.path.clone());
                    MenuItem::new(part.label.clone(), move |_, cx| {
                        shell.update(cx, |shell, cx| shell.reveal_folder(folder.clone(), cx));
                    })
                    .icon(IconName::Folder01Icon)
                }))
            },
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(parts: &[Part]) -> Vec<&str> {
        parts.iter().map(|part| part.label.as_ref()).collect()
    }

    #[test]
    fn long_paths_hide_their_middle() {
        let short = Trail::new("Projects/Glyph/Plan.v2.md");
        assert_eq!(labels(&short.end), ["Projects", "Glyph", "Plan.v2"]);
        let long = Trail::new("a/b/c/d/e.md");
        assert_eq!(labels(&long.start), ["a"]);
        assert_eq!(labels(&long.hidden), ["b", "c"]);
        assert_eq!(labels(&long.end), ["d", "e"]);
        assert_eq!(long.end[0].path, "a/b/c/d");
        assert_eq!(display_name(".hidden"), ".hidden");
    }
}

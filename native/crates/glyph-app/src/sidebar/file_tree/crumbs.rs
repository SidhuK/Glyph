use glyph_core::{file_tree::names::space_label, rel_path::is_same_or_inside};
use gpui::{Context, FontWeight, IntoElement, Role, SharedString, div, prelude::*, px};

use super::FileTree;
use crate::{
    assets::IconName,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Icon, Named as _},
};

struct Crumb {
    label: SharedString,
    path: SharedString,
}

fn crumbs(space: &str, dir: &str) -> Vec<Crumb> {
    let mut parts = vec![Crumb {
        label: space_label(Some(space)).into(),
        path: "".into(),
    }];
    let mut path = String::new();
    for part in dir.split('/').filter(|part| !part.is_empty()) {
        if !path.is_empty() {
            path.push('/');
        }
        path.push_str(part);
        parts.push(Crumb {
            label: part.to_owned().into(),
            path: path.clone().into(),
        });
    }
    parts
}

impl FileTree {
    fn go_to_crumb(&mut self, path: SharedString, cx: &mut Context<Self>) {
        let leaves_tab = self
            .shown_tab
            .as_ref()
            .is_some_and(|tab| !is_same_or_inside(&path, tab));
        if path.is_empty() || leaves_tab {
            self.exit_dir(cx);
        } else {
            self.enter_dir(path, cx);
        }
    }

    pub(super) fn render_crumbs(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let parts = crumbs(&self.context.space, &self.root());
        let last = parts.len() - 1;
        let theme = cx.theme();
        let colors = theme.colors;
        let (text, icon, radius) = (theme.scale.text.base, theme.scale.icon.xs, theme.radius.sm);
        let parts: Vec<_> = parts
            .into_iter()
            .enumerate()
            .map(|(index, part)| {
                let is_last = index == last;
                let button = div()
                    .id(("folder-crumb", index))
                    .flex()
                    .h(px(24.))
                    .items_center()
                    .px(px(3.))
                    .rounded(radius)
                    .text_size(text)
                    .font_weight(FontWeight::MEDIUM)
                    .whitespace_nowrap()
                    .text_color(if is_last {
                        colors.text_primary
                    } else {
                        colors.text_tertiary
                    })
                    .named(Role::Button, part.label.clone())
                    .child(part.label)
                    .when(!is_last, |button| {
                        button
                            .cursor_pointer()
                            .hover(move |style| style.text_color(colors.text_primary))
                            .tab_index(0)
                            .inner_focus_ring(cx)
                            .on_click(cx.listener(move |tree, _, _, cx| {
                                tree.go_to_crumb(part.path.clone(), cx);
                            }))
                    });
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .child(button)
                    .when(!is_last, |part| {
                        part.child(
                            Icon::new(IconName::ArrowRight01Icon)
                                .size(icon)
                                .color(colors.text_quaternary),
                        )
                    })
            })
            .collect();
        div()
            .id("folder-crumbs")
            .flex()
            .w_full()
            .px(px(8.))
            .items_center()
            .overflow_x_scroll()
            .children(parts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_parent_folder_is_a_crumb() {
        let parts = crumbs("/Users/me/Notes", "Work/Plans");
        let shown: Vec<_> = parts
            .iter()
            .map(|part| (part.label.as_ref(), part.path.as_ref()))
            .collect();
        assert_eq!(
            shown,
            [("Notes", ""), ("Work", "Work"), ("Plans", "Work/Plans")]
        );
    }
}

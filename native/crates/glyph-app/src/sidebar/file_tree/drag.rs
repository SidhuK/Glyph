use std::time::Duration;

use glyph_core::rel_path::{is_same_or_inside, parent_dir};
use gpui::{
    Bounds, Context, Div, DragMoveEvent, ExternalPaths, Pixels, Point, Render, SharedString,
    Stateful, Task, Window, div, prelude::*, px,
};

use super::FileTree;
use crate::{
    assets::IconName,
    theme::{
        ActiveTheme as _,
        color::{fade, mix},
        ring,
    },
    ui::{Glyph, Icon, landed},
};

pub(super) const ARM_DELAY: Duration = Duration::from_millis(600);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DraggedEntry {
    pub path: SharedString,
    pub label: SharedString,
    pub is_dir: bool,
}

pub struct EntryGhost {
    pub icon: Glyph,
    pub label: SharedString,
}

impl Render for EntryGhost {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let surface = if theme.is_dark() {
            mix(colors.bg_primary, 90., colors.bg_secondary)
        } else {
            colors.bg_primary
        };
        let mut shadow = theme.floating_shadow();
        shadow.push(ring(1., fade(colors.interactive_accent, 28.)));
        div()
            .flex()
            .h(px(28.))
            .max_w(px(260.))
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .rounded(theme.radius.r8)
            .border_1()
            .border_color(mix(colors.interactive_accent, 72., colors.border_default))
            .bg(surface)
            .shadow(shadow)
            .font_family(theme.fonts.ui.clone())
            .text_size(theme.scale.text.sm)
            .text_color(colors.text_primary)
            .child(self.icon.clone().size(theme.scale.icon.lg))
            .child(div().truncate().child(self.label.clone()))
    }
}

impl DraggedEntry {
    pub fn ghost(&self) -> EntryGhost {
        let icon = if self.is_dir {
            IconName::Folder01Icon
        } else {
            IconName::NoteIcon
        };
        EntryGhost {
            icon: Icon::new(icon).into(),
            label: self.label.clone(),
        }
    }
}

pub(super) struct DropTarget {
    pub dir: SharedString,
    _arming: Option<Task<()>>,
}

fn accepts(entry: &DraggedEntry, dir: &str) -> bool {
    !(entry.is_dir && is_same_or_inside(dir, &entry.path))
}

impl FileTree {
    pub(super) fn is_target(&self, dir: &str) -> bool {
        self.target.as_ref().is_some_and(|target| target.dir == dir)
    }

    fn target_at(
        &self,
        position: Point<Pixels>,
        bounds: Bounds<Pixels>,
        external: bool,
        window: &Window,
    ) -> Option<SharedString> {
        if !bounds.contains(&position) {
            return None;
        }
        let scrolled = self.scroll.base_handle().offset().y;
        let mut remaining = position.y - bounds.top() - px(super::TOP_PADDING) - scrolled;
        let sizes = self.sizes(window);
        let index = sizes.iter().position(|size| {
            let is_here = remaining < size.height;
            remaining -= size.height;
            is_here
        });
        let row = index
            .and_then(|index| index.checked_sub(self.header_rows()))
            .and_then(|index| self.rows.get(index));
        Some(match row {
            Some(row) if row.is_dir() => row.path().to_owned().into(),
            Some(row) if external => parent_dir(row.path()).to_owned().into(),
            _ => self.root(),
        })
    }

    fn aim(
        &mut self,
        dir: Option<SharedString>,
        arms: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.target.as_ref().map(|target| &target.dir) == dir.as_ref() {
            return;
        }
        self.target = dir.map(|dir| {
            let closed = !dir.is_empty()
                && Some(&dir) != self.focused.as_ref()
                && !self.context.files.read(cx).tree().is_expanded(&dir);
            let arming = (arms && closed).then(|| {
                let dir = dir.clone();
                cx.spawn_in(window, async move |tree, cx| {
                    cx.background_executor().timer(ARM_DELAY).await;
                    let opened = tree.update(cx, |tree, cx| {
                        if tree.is_target(&dir) && cx.has_active_drag() {
                            tree.context
                                .files
                                .update(cx, |files, cx| files.open_dirs(vec![dir.to_string()], cx));
                        }
                    });
                    if let Err(error) = opened {
                        tracing::debug!(%error, "the file tree closed during a drag");
                    }
                })
            });
            DropTarget {
                dir,
                _arming: arming,
            }
        });
        cx.notify();
    }

    pub(super) fn is_arming(&self, dir: &str) -> bool {
        self.target
            .as_ref()
            .is_some_and(|target| target.dir == dir && target._arming.is_some())
    }

    pub(super) fn accept_drops(
        &self,
        pane: Stateful<Div>,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        pane.on_drag_move(
            cx.listener(|tree, event: &DragMoveEvent<DraggedEntry>, window, cx| {
                let target = tree.target_at(event.event.position, event.bounds, false, window);
                let entry = event.drag(cx).clone();
                let target = target.filter(|dir| accepts(&entry, dir));
                tree.aim(target, true, window, cx);
            }),
        )
        .on_drag_move(
            cx.listener(|tree, event: &DragMoveEvent<ExternalPaths>, window, cx| {
                let target = tree.target_at(event.event.position, event.bounds, true, window);
                tree.aim(target, false, window, cx);
            }),
        )
        .on_drop(cx.listener(|tree, entry: &DraggedEntry, window, cx| {
            let Some(target) = tree.target.take() else {
                return;
            };
            landed(cx);
            cx.notify();
            tree.context.move_path(
                &entry.path,
                &target.dir,
                window,
                cx,
                |context, moved, _, cx| {
                    context
                        .files
                        .update(cx, |files, cx| files.flash(moved.into(), cx));
                },
            );
        }))
        .on_drop(cx.listener(|tree, paths: &ExternalPaths, window, cx| {
            let Some(target) = tree.target.take() else {
                return;
            };
            cx.notify();
            let paths = paths.paths().to_vec();
            tree.context
                .import_paths(paths, &target.dir, None, window, cx);
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_cannot_land_inside_itself() {
        let folder = DraggedEntry {
            path: "Work".into(),
            label: "Work".into(),
            is_dir: true,
        };
        assert!(!accepts(&folder, "Work"));
        assert!(!accepts(&folder, "Work/Plans"));
        assert!(accepts(&folder, "Workshop"));
        assert!(accepts(&folder, ""));
    }
}

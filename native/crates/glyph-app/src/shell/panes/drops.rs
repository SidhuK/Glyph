use glyph_core::{
    rel_path::{is_excalidraw_path, is_markdown_path, is_workspace_document_path},
    workspace::{SplitEdge, TabDrop, TabId},
};
use gpui::{
    App, Bounds, Context, Div, DragMoveEvent, IntoElement, Pixels, Point, SharedString, Stateful,
    div, prelude::*, px,
};

use super::PaneArea;
use crate::{
    sidebar::DraggedEntry,
    theme::{ActiveTheme as _, color::fade, ring},
    ui::landed,
};

const EDGE_ZONE: f32 = 0.3;
const PREVIEW_INSET: f32 = 8.;
const PREVIEW_GAP: f32 = 12.;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct DraggedTab {
    pub id: TabId,
    pub pane: SharedString,
    pub label: SharedString,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Preview {
    pane: String,
    place: Option<SplitEdge>,
}

fn place_at(position: Point<Pixels>, bounds: Bounds<Pixels>) -> Option<SplitEdge> {
    let x = (position.x - bounds.left()) / bounds.size.width;
    let y = (position.y - bounds.top()) / bounds.size.height;
    if y < EDGE_ZONE {
        Some(SplitEdge::Top)
    } else if y > 1. - EDGE_ZONE {
        Some(SplitEdge::Bottom)
    } else if x < EDGE_ZONE {
        Some(SplitEdge::Left)
    } else if x > 1. - EDGE_ZONE {
        Some(SplitEdge::Right)
    } else {
        None
    }
}

fn opens_in_pane(entry: &DraggedEntry, shown: Option<&str>) -> bool {
    let joins_canvas = is_markdown_path(&entry.path) && shown.is_some_and(is_excalidraw_path);
    !entry.is_dir && is_workspace_document_path(&entry.path) && !joins_canvas
}

impl PaneArea {
    fn aim(&mut self, pane: &str, preview: Option<Preview>, cx: &mut Context<Self>) {
        let is_here = self
            .preview
            .as_ref()
            .is_some_and(|shown| shown.pane == pane);
        if (preview.is_some() || is_here) && self.preview != preview {
            self.preview = preview;
            cx.notify();
        }
    }

    fn shown_file(&self, pane: &str, cx: &App) -> Option<String> {
        let tabs = self.context.navigation.read(cx).tabs();
        let path = tabs.pane(pane).active_tab?.content.file_path()?;
        Some(path.to_owned())
    }

    fn take_place(&mut self, pane: &str, cx: &mut Context<Self>) -> Option<Option<SplitEdge>> {
        let preview = self.preview.take().filter(|preview| preview.pane == pane);
        cx.notify();
        Some(preview?.place)
    }

    pub(super) fn follow_drags(
        &self,
        pane: Stateful<Div>,
        pane_id: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (over_tab, over_file) = (pane_id.to_owned(), pane_id.to_owned());
        pane.on_drag_move(
            cx.listener(move |area, event: &DragMoveEvent<DraggedTab>, _, cx| {
                let position = event.event.position;
                let tab = event.drag(cx).clone();
                let is_own = tab.pane.as_ref() == over_tab;
                let on_strip = is_own
                    && area
                        .strips
                        .get(&over_tab)
                        .is_some_and(|strip| strip.contains(position));
                let place = place_at(position, event.bounds);
                let shown =
                    event.bounds.contains(&position) && !on_strip && !(is_own && place.is_none());
                let preview = shown.then(|| Preview {
                    pane: over_tab.clone(),
                    place,
                });
                area.aim(&over_tab, preview, cx);
            }),
        )
        .on_drag_move(cx.listener(
            move |area, event: &DragMoveEvent<DraggedEntry>, _, cx| {
                let position = event.event.position;
                let content = area.shown_file(&over_file, cx);
                let shown = event.bounds.contains(&position)
                    && opens_in_pane(event.drag(cx), content.as_deref());
                let preview = shown.then(|| Preview {
                    pane: over_file.clone(),
                    place: place_at(position, event.bounds),
                });
                area.aim(&over_file, preview, cx);
            },
        ))
    }

    pub(super) fn accept_drops(
        &self,
        pane: Stateful<Div>,
        pane_id: &str,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let (drop_tab, drop_file) = (pane_id.to_owned(), pane_id.to_owned());
        pane.on_drop(cx.listener(move |area, tab: &DraggedTab, _, cx| {
            let Some(place) = area.take_place(&drop_tab, cx) else {
                return;
            };
            landed(cx);
            let drop = place.map_or(TabDrop::Center, TabDrop::Edge);
            area.context.navigation.update(cx, |navigation, cx| {
                navigation.change(cx, |tabs| tabs.move_tab(tab.id, &drop_tab, drop));
            });
        }))
        .on_drop(cx.listener(move |area, entry: &DraggedEntry, _, cx| {
            let Some(place) = area.take_place(&drop_file, cx) else {
                return;
            };
            landed(cx);
            area.context.navigation.update(cx, |navigation, cx| {
                navigation.change(cx, |tabs| match place {
                    Some(edge) => tabs.split_with_file(&drop_file, edge, &entry.path),
                    None => {
                        tabs.open_file_in_pane(&entry.path, &drop_file);
                    }
                });
            });
        }))
    }

    pub(super) fn render_preview(
        &self,
        pane: &str,
        cx: &Context<Self>,
    ) -> Option<impl IntoElement + use<>> {
        let preview = self.preview.as_ref().filter(|shown| shown.pane == pane)?;
        let theme = cx.theme();
        let accent = theme.colors.interactive_accent;
        let area = div()
            .rounded(theme.radius.lg)
            .bg(fade(accent, 12.))
            .shadow(vec![ring(2., fade(accent, 92.)).inset()]);
        let spacer = || div().flex_1();
        let area = area.flex_1();
        let frame = div()
            .absolute()
            .inset_0()
            .p(px(PREVIEW_INSET))
            .gap(px(PREVIEW_GAP))
            .flex();
        Some(match preview.place {
            Some(SplitEdge::Left) => frame.child(area).child(spacer()),
            Some(SplitEdge::Right) => frame.child(spacer()).child(area),
            Some(SplitEdge::Top) => frame.flex_col().child(area).child(spacer()),
            Some(SplitEdge::Bottom) => frame.flex_col().child(spacer()).child(area),
            None => frame.child(area),
        })
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    #[test]
    fn edges_split_and_the_middle_joins() {
        let bounds = Bounds::new(point(px(100.), px(50.)), size(px(1000.), px(500.)));
        let at = |x: f32, y: f32| place_at(point(px(100. + x), px(50. + y)), bounds);
        assert_eq!(at(500., 250.), None);
        assert_eq!(at(100., 250.), Some(SplitEdge::Left));
        assert_eq!(at(900., 250.), Some(SplitEdge::Right));
        assert_eq!(at(100., 100.), Some(SplitEdge::Top));
        assert_eq!(at(500., 400.), Some(SplitEdge::Bottom));
    }

    #[test]
    fn only_documents_open_in_a_pane() {
        let entry = |path: &'static str, is_dir| DraggedEntry {
            path: path.into(),
            label: path.into(),
            is_dir,
        };
        assert!(opens_in_pane(&entry("a.md", false), Some("b.md")));
        assert!(!opens_in_pane(&entry("a", true), None));
        assert!(!opens_in_pane(&entry("a.zip", false), None));
        assert!(!opens_in_pane(&entry("a.md", false), Some("b.excalidraw")));
        assert!(opens_in_pane(&entry("a.pdf", false), Some("b.excalidraw")));
    }
}

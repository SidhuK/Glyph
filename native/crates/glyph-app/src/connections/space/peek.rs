use std::collections::HashMap;

use glyph_core::{
    api::space_read_text_previews_batch, connections::NodeKind,
    note_text::preview::markdown_preview_snippet,
};
use gpui::{
    AnyElement, Context, Div, FontWeight, SharedString, Window, div, prelude::*, px, relative,
};

use super::{data::note_count, view::SpaceView};
use crate::{
    assets::IconName,
    connections::graph::Hover,
    t,
    theme::{ActiveTheme as _, color::mix},
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _, tabular},
};

const WIDTH: f32 = 250.;
const GAP: f32 = 12.;
const MARGIN: f32 = 12.;
const HEIGHT: f32 = 160.;
const TOP: f32 = 10.;
const PREVIEW_BYTES: u32 = 4096;
const PREVIEW_LINES: usize = 3;
const HOVER_PREVIEW_LINES: usize = 2;
const OPEN_HOVER: f32 = 88.;

#[derive(Clone, Debug, PartialEq)]
pub enum Preview {
    Loading,
    Ready(SharedString),
    Failed,
}

#[derive(Default)]
pub struct Previews(HashMap<String, Preview>);

impl Previews {
    pub fn forget(&mut self) {
        self.0.retain(|_, preview| *preview == Preview::Loading);
    }
}

pub fn float(cx: &Context<SpaceView>) -> Div {
    let theme = cx.theme();
    div()
        .absolute()
        .top(px(TOP))
        .rounded(theme.radius.lg)
        .bg(theme.colors.bg_primary)
        .shadow(theme.card_float_shadow())
        .text_color(theme.colors.text_primary)
}

fn place(hover: Hover) -> (f32, f32) {
    let right = hover.at.x + hover.radius + GAP;
    let left = match right + WIDTH + MARGIN <= hover.area.width {
        true => right,
        false => hover.at.x - hover.radius - GAP - WIDTH,
    };
    let lowest = hover.area.height - HEIGHT - MARGIN;
    let top = (hover.at.y - hover.radius).min(lowest).max(MARGIN);
    (left.max(MARGIN), top)
}

fn folder_of(path: &str) -> Option<&str> {
    let folder = path.rsplit_once('/')?.0;
    Some(folder.rsplit('/').next().unwrap_or(folder)).filter(|name| !name.is_empty())
}

impl SpaceView {
    fn preview(&mut self, id: &str, window: &Window, cx: &mut Context<Self>) -> Preview {
        if let Some(known) = self.previews.0.get(id) {
            return known.clone();
        }
        self.previews.0.insert(id.to_owned(), Preview::Loading);
        let path = id.to_owned();
        let read = self.context.run(cx, move |core, window| {
            let read =
                space_read_text_previews_batch(core, window, vec![path], Some(PREVIEW_BYTES))?;
            match read.into_iter().next() {
                Some(document) => match document.error {
                    Some(error) => Err(error),
                    None => Ok(document.text.unwrap_or_default()),
                },
                None => Ok(String::new()),
            }
        });
        let id = id.to_owned();
        cx.spawn_in(window, async move |this, cx| {
            let preview = match read.await {
                Ok(text) => Preview::Ready(markdown_preview_snippet(&text, PREVIEW_LINES).into()),
                Err(error) => {
                    tracing::warn!(%error, "could not read a note for its preview");
                    Preview::Failed
                }
            };
            let shown = this.update(cx, |view, cx| {
                view.previews.0.insert(id, preview);
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the connections closed before a preview was read");
            }
        })
        .detach();
        Preview::Loading
    }

    fn facts(&self, node: usize, cx: &Context<Self>) -> Vec<SharedString> {
        let graph = self.graph(cx);
        let shown = &graph.nodes[node];
        if shown.kind == NodeKind::Tag {
            return vec![t!(
                "connections.peek.notes",
                count = note_count(&graph, node)
            )];
        }
        let links = self.links(node, cx);
        let is_alone = links.out + links.back == 0;
        let facts = [
            (links.out > 0).then(|| t!("connections.peek.links", count = links.out)),
            (links.back > 0).then(|| t!("connections.peek.backlinks", count = links.back)),
            is_alone.then(|| t!("connections.peek.noLinks")),
            folder_of(&shown.id).map(|folder| folder.to_owned().into()),
        ];
        facts.into_iter().flatten().collect()
    }

    fn card(
        &mut self,
        node: usize,
        hint: Option<SharedString>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let graph = self.graph(cx);
        let shown = &graph.nodes[node];
        let preview = match shown.kind {
            NodeKind::Note => self.preview(&shown.id, window, cx),
            NodeKind::Tag => Preview::Loading,
        };
        let is_hover = hint.is_some();
        let lines = if is_hover {
            HOVER_PREVIEW_LINES
        } else {
            PREVIEW_LINES
        };
        let preview = match preview {
            Preview::Ready(text) if !text.is_empty() => Some(text),
            Preview::Failed => Some(t!("connections.peek.previewFailed")),
            _ => None,
        };
        let mut facts = self.facts(node, cx);
        facts.extend(hint);
        let theme = cx.theme();
        let colors = theme.colors;
        float(cx)
            .flex()
            .flex_col()
            .gap(px(4.))
            .w(px(WIDTH))
            .px(px(14.))
            .py(px(12.))
            .child(
                div()
                    .text_size(theme.scale.text.sm)
                    .font_weight(FontWeight::SEMIBOLD)
                    .line_height(relative(1.3))
                    .when(is_hover, |title| {
                        title.line_clamp(HOVER_PREVIEW_LINES).text_ellipsis()
                    })
                    .child(shown.label()),
            )
            .children(preview.map(|preview| {
                div()
                    .text_size(theme.scale.text.xs)
                    .line_height(relative(1.45))
                    .text_color(colors.text_secondary)
                    .line_clamp(lines)
                    .text_ellipsis()
                    .child(preview)
            }))
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap_x(px(10.))
                    .gap_y(px(2.))
                    .mt(px(6.))
                    .text_size(theme.scale.text.xs2)
                    .text_color(colors.text_tertiary)
                    .font_features(tabular())
                    .children(facts),
            )
    }

    pub(super) fn hover_peek(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let view = self.view.read(cx);
        let hover = view
            .hover()
            .filter(|hover| view.selected() != Some(hover.node))?;
        let hint = Some(t!("connections.peek.clickToFocus"));
        let (left, top) = place(hover);
        let peek = self
            .card(hover.node, hint, window, cx)
            .debug_selector(|| "connections-hover-peek".into())
            .left(px(left))
            .top(px(top))
            .max_h(px(HEIGHT))
            .overflow_hidden();
        Some(peek.into_any_element())
    }

    pub(super) fn inspector(
        &mut self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let node = self.view.read(cx).selected()?;
        let is_note = self.graph(cx).nodes[node].kind == NodeKind::Note;
        let card = self.card(node, None, window, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let button = |id: &'static str| {
            div()
                .id(id)
                .debug_selector(move || id.into())
                .flex()
                .flex_grow(1.)
                .flex_shrink(0.)
                .h(px(26.))
                .items_center()
                .justify_center()
                .gap(px(4.))
                .px(px(10.))
                .rounded(theme.radius.md)
                .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                .text_size(theme.scale.text.sm)
                .font_weight(FontWeight::MEDIUM)
                .whitespace_nowrap()
                .tab_index(0)
        };
        let open_label = match is_note {
            true => t!("connections.inspector.openNote"),
            false => t!("connections.inspector.showNotes"),
        };
        let open = button("connections-open")
            .focus_ring(cx)
            .bg(colors.text_primary)
            .text_color(colors.bg_primary)
            .hover_fill(HoverFill::new(
                mix(colors.text_primary, OPEN_HOVER, colors.bg_primary),
                theme.radius.md,
            ))
            .named_button(open_label.clone())
            .child(open_label)
            .on_click(cx.listener(|view, _, window, cx| view.open_selected(window, cx)));
        let start = button("connections-path-start")
            .inner_focus_ring(cx)
            .named_button(t!("connections.inspector.pathFromHere"))
            .child(Icon::new(IconName::Route01Icon).size(theme.scale.icon.sm))
            .child(t!("connections.inspector.pathFromHere"))
            .on_click(cx.listener(|view, _, _, cx| {
                if let Some(selected) = view.selected.clone() {
                    view.route.start(&selected);
                    view.show_route(cx);
                }
            }));
        let inspector = card
            .debug_selector(|| "connections-inspector".into())
            .right(px(16.))
            .occlude()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .gap(px(6.))
                    .mt(px(8.))
                    .child(open)
                    .child(start),
            );
        Some(inspector.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use gpui::{point, size};

    use super::*;

    #[test]
    fn the_peek_stays_inside_the_view() {
        let hover = |x: f32, y: f32| Hover {
            node: 0,
            at: point(x, y),
            radius: 8.,
            area: size(800., 600.),
        };
        assert_eq!(place(hover(100., 200.)), (120., 192.));
        assert_eq!(place(hover(700., 200.)), (430., 192.));
        assert_eq!(place(hover(100., 590.)).1, 428.);
        assert_eq!(place(hover(100., 2.)).1, MARGIN);
    }

    #[test]
    fn a_note_names_its_nearest_folder() {
        assert_eq!(folder_of("Work/Deep/Plan.md"), Some("Deep"));
        assert_eq!(folder_of("Plan.md"), None);
    }
}

use glyph_core::ai_chat::Citation;
use gpui::{AnyElement, Context, IntoElement, SharedString, div, prelude::*, px, relative};

use super::AssistantView;
use crate::{
    ai::brief,
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hinted as _, HoverFill, HoverFilled as _, Icon, Named as _},
};

impl AssistantView {
    pub(super) fn citations(&self, cx: &mut Context<Self>) -> Option<AnyElement> {
        let found = self
            .assistant
            .read(cx)
            .conversation()
            .timeline()
            .citations();
        if found.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let link = |id: &'static str, index: usize, citation: &Citation, label: String| {
            let hint = brief(citation.snippet.as_deref().unwrap_or(&citation.path));
            let path = SharedString::from(citation.path.clone());
            div()
                .id((id, index))
                .debug_selector(move || format!("{id}-{index}"))
                .relative()
                .cursor_pointer()
                .tab_index(0)
                .inner_focus_ring(cx)
                .hinted(hint)
                .named_link(label.clone())
                .child(label)
                .on_click(cx.listener(move |view, _, _, cx| {
                    view.context.open_file(path.clone(), cx);
                }))
        };
        let references = found.iter().enumerate().map(|(index, citation)| {
            link("footnote", index, citation, format!("[{}]", index + 1))
                .hover(move |style| style.text_color(colors.text_primary))
        });
        let references = div().flex().gap(px(4.)).mt(px(2.)).children(references);
        let is_open = self.are_citations_open;
        let toggle = div()
            .id("cited-notes")
            .named_button(t!("ai.thread.citedNotes"))
            .aria_expanded(is_open)
            .debug_selector(|| "cited-notes".into())
            .flex()
            .items_center()
            .gap(px(6.))
            .cursor_pointer()
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(t!("ai.thread.citedNotes"))
            .child(
                Icon::new(IconName::ArrowDown)
                    .size(theme.scale.icon.sm)
                    .turn(if is_open { 0.5 } else { 0. }),
            )
            .on_click(cx.listener(|view, _, _, cx| {
                view.are_citations_open = !view.are_citations_open;
                cx.notify();
            }));
        let list = is_open.then(|| {
            let links = found.iter().enumerate().map(|(index, citation)| {
                let label = format!("[{}] {}", index + 1, citation.path);
                link("cited-note", index, citation, label)
                    .max_w_full()
                    .py(px(4.))
                    .px(px(8.))
                    .rounded(theme.radius.md)
                    .truncate()
                    .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                    .hover(move |style| style.text_color(colors.text_primary))
            });
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(4.))
                .children(links)
        });
        Some(
            div()
                .flex()
                .flex_col()
                .items_start()
                .gap(px(6.))
                .min_w_0()
                .text_size(theme.scale.text.xs)
                .line_height(relative(1.3))
                .text_color(colors.text_secondary)
                .child(references)
                .child(toggle)
                .children(list)
                .into_any_element(),
        )
    }
}

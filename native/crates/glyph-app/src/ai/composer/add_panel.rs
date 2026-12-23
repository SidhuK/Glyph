use glyph_core::ai_chat::{ContextEntry, context_suggestions};
use gpui::{
    AnyElement, App, Context, Focusable as _, FontWeight, IntoElement, SharedString, Window, div,
    prelude::*, px, relative,
};

use super::{Composer, ComposerEvent, PANEL_GAP, draft};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{
        FocusRing as _, HoverFill, HoverFilled as _, IconButton, Named as _, bare_input, surface,
    },
};

const LIST_HEIGHT: f32 = 160.;
const CLOSE_SIZE: f32 = 20.;

impl Composer {
    pub(super) fn shows_add_panel(&self, cx: &App) -> bool {
        let is_mentioning = || draft::add_trigger(&self.input.read(cx).content()).is_some();
        self.is_searching || (!self.is_dismissed && is_mentioning())
    }

    pub(super) fn close_panel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_searching = false;
        self.is_dismissed = true;
        self.search
            .update(cx, |search, cx| search.set_value("", window, cx));
        cx.emit(ComposerEvent::Edited);
        cx.notify();
    }

    fn suggestions(&self, cx: &App) -> Vec<ContextEntry> {
        let query = self.search.read(cx).value();
        context_suggestions(self.assistant.read(cx).index(), &query)
    }

    fn has_query(&self, cx: &App) -> bool {
        !self.search.read(cx).value().trim().is_empty()
    }

    pub(super) fn add_first_suggestion(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.shows_add_panel(cx) || !self.has_query(cx) {
            return false;
        }
        let Some(first) = self.suggestions(cx).into_iter().next() else {
            return false;
        };
        self.add_context(first.kind, &first.path, window, cx);
        true
    }

    fn suggestion_row(
        &self,
        index: usize,
        entry: ContextEntry,
        is_next: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let label = match entry.path.as_str() {
            "" => t!("ai.composer.space"),
            path => SharedString::from(path.to_owned()),
        };
        div()
            .id(("context", index))
            .named_button(label.clone())
            .debug_selector({
                let label = label.clone();
                move || format!("context-{label}")
            })
            .flex()
            .flex_none()
            .items_center()
            .min_h(px(28.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .cursor_pointer()
            .tab_index(0)
            .inner_focus_ring(cx)
            .font_weight(FontWeight::MEDIUM)
            .when(is_next, |row| row.bg(colors.bg_hover))
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .child(div().min_w_0().truncate().child(label))
            .on_click(cx.listener(move |composer, _, window, cx| {
                composer.add_context(entry.kind, &entry.path, window, cx);
            }))
    }

    pub(super) fn add_panel(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.shows_add_panel(cx) {
            return None;
        }
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let has_query = self.has_query(cx);
        let error = self.assistant.read(cx).index_error().cloned();
        let found = self.suggestions(cx);
        let empty = found.is_empty().then(|| {
            let text = if has_query {
                t!("ai.composer.noResults")
            } else {
                t!("ai.composer.searchHint")
            };
            div()
                .p(px(8.))
                .text_center()
                .text_size(theme.scale.text.xs)
                .text_color(colors.text_tertiary)
                .child(text)
        });
        let rows: Vec<_> = found
            .into_iter()
            .enumerate()
            .map(|(index, entry)| {
                let is_next = has_query && index == 0;
                self.suggestion_row(index, entry, is_next, cx)
                    .into_any_element()
            })
            .collect();
        let border = if self.search.focus_handle(cx).is_focused(window) {
            colors.border_strong
        } else {
            colors.border_default
        };
        let search = div()
            .flex()
            .items_center()
            .h(px(28.))
            .pl(px(8.))
            .pr(px(4.))
            .rounded(theme.radius.md)
            .border_1()
            .border_color(border)
            .bg(colors.bg_primary)
            .child(bare_input(&self.search).text_size(theme.scale.text.sm))
            .child(
                IconButton::new("close-context", IconName::Close)
                    .size(px(CLOSE_SIZE))
                    .icon_size(theme.scale.icon.xs)
                    .hint(t!("editor:selectionAi.close"))
                    .on_click(cx.listener(|composer, _, window, cx| {
                        composer.close_panel(window, cx);
                        composer.focus(window, cx);
                    })),
            );
        let error = error.map(|error| {
            div()
                .py(px(6.))
                .px(px(10.))
                .rounded(theme.radius.md)
                .bg(colors.status_danger_bg)
                .text_color(colors.status_danger_fg)
                .text_size(theme.scale.text.xs)
                .child(error)
        });
        let panel = surface(cx)
            .debug_selector(|| "add-context".into())
            .gap(px(4.))
            .mb(px(PANEL_GAP))
            .p(px(4.))
            .line_height(relative(1.4))
            .child(search)
            .children(error)
            .child(
                div()
                    .id("context-list")
                    .flex()
                    .flex_col()
                    .gap(px(1.))
                    .max_h(px(LIST_HEIGHT))
                    .overflow_y_scroll()
                    .children(rows)
                    .children(empty),
            );
        Some(panel.into_any_element())
    }
}

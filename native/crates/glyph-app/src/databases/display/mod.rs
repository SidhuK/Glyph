mod chips;
mod controls;
mod filter_inputs;
mod filter_row;
mod filters;
mod folder_picker;
mod properties;
mod rows;
mod source;
mod tag_picker;

use gpui::{Context, Entity, IntoElement, Render, Subscription, Window, div, prelude::*, px};

#[cfg(test)]
pub use self::chips::default_columns;
pub use self::{chips::card_fields, controls::outlined_select, rows::option_row};
use self::{filter_inputs::FilterInputs, source::SourceInput, tag_picker::TagPicker};
use crate::{databases::state::Collections, theme::ActiveTheme as _, ui::FloatingSurface};

const WIDTH: f32 = 348.;
const MAX_HEIGHT: f32 = 640.;
const WINDOW_MARGIN: f32 = 96.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Filters,
    Source,
}

pub struct DisplayPanel {
    collections: Entity<Collections>,
    expanded: Option<Section>,
    filters: FilterInputs,
    source: SourceInput,
    source_tag: Entity<TagPicker>,
    _changes: Subscription,
}

impl DisplayPanel {
    pub fn new(
        collections: Entity<Collections>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let source_tag = Self::source_tag_picker(&collections, window, cx);
        let changes = cx.observe_in(&collections, window, |panel, _, window, cx| {
            panel.sync(window, cx);
            cx.notify();
        });
        let mut panel = Self {
            collections,
            expanded: None,
            filters: FilterInputs::default(),
            source: SourceInput::new(window, cx),
            source_tag,
            _changes: changes,
        };
        panel.sync(window, cx);
        panel
    }

    pub fn collapse(&mut self, cx: &mut Context<Self>) {
        self.expanded = None;
        cx.notify();
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(active) = self.collections.read(cx).active().cloned() else {
            return;
        };
        self.sync_filters(&active, window, cx);
        self.sync_source(&active, window, cx);
    }

    fn toggle(&mut self, section: Section, cx: &mut Context<Self>) {
        self.expanded = (self.expanded != Some(section)).then_some(section);
        cx.notify();
    }
}

impl Render for DisplayPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let collections = self.collections.read(cx);
        let (active, error) = (collections.active().cloned(), collections.error().cloned());
        let Some(active) = active else {
            return div().into_any_element();
        };
        let height = (window.viewport_size().height - px(WINDOW_MARGIN)).min(px(MAX_HEIGHT));
        let theme = cx.theme();
        let error = error.map(|error| {
            div()
                .mx(px(14.))
                .mb(px(6.))
                .text_size(theme.scale.text.xs)
                .text_color(theme.colors.text_error)
                .child(error)
        });
        let leading = theme.scale.leading(theme.scale.text.sm, 1.4);
        FloatingSurface::new()
            .w(px(WIDTH))
            .line_height(leading)
            .child(
                div()
                    .id("display-panel")
                    .flex()
                    .flex_col()
                    .max_h(height)
                    .py(px(6.))
                    .overflow_y_scroll()
                    .children(error)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .px(px(6.))
                            .pb(px(6.))
                            .child(self.render_grouping(&active, cx))
                            .child(self.render_ordering(&active, cx))
                            .child(self.render_filter_row(&active, cx))
                            .child(self.render_source_row(&active, cx)),
                    )
                    .child(self.render_properties(&active, cx)),
            )
            .into_any_element()
    }
}

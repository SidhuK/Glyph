use std::rc::Rc;

use glyph_core::{
    api::{DatabaseColumn, DatabaseFilter},
    databases::filter_options::FilterOperator,
};
use gpui::{Context, Entity, Focusable as _, SharedString, Subscription, Window, prelude::*};

use super::{DisplayPanel, tag_picker::TagPicker};
use crate::{
    databases::state::ActiveView,
    t,
    ui::{InputEvent, InputState},
};

pub(super) enum FilterValue {
    None,
    Text {
        input: Entity<InputState>,
        _changes: Subscription,
    },
    Tag(Entity<TagPicker>),
}

#[derive(Default)]
pub(super) struct FilterInputs(pub(super) Vec<FilterValue>);

#[derive(PartialEq)]
enum ValueKind {
    None,
    Text,
    Tag,
}

fn value_kind(filter: &DatabaseFilter, columns: &[DatabaseColumn]) -> ValueKind {
    let operator = FilterOperator::parse(&filter.operator);
    if !operator.is_some_and(FilterOperator::needs_value) {
        return ValueKind::None;
    }
    let mut columns = columns.iter();
    let column = columns.find(|column| column.id == filter.column_id);
    match column.is_some_and(DatabaseColumn::is_tags) {
        true => ValueKind::Tag,
        false => ValueKind::Text,
    }
}

impl FilterValue {
    fn kind(&self) -> ValueKind {
        match self {
            Self::None => ValueKind::None,
            Self::Text { .. } => ValueKind::Text,
            Self::Tag(_) => ValueKind::Tag,
        }
    }
}

impl DisplayPanel {
    pub(super) fn sync_filters(
        &mut self,
        active: &Rc<ActiveView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let filters = &active.view.filters;
        self.filters.0.truncate(filters.len());
        for (index, filter) in filters.iter().enumerate() {
            let kind = value_kind(filter, &active.columns);
            let text = SharedString::from(filter.value_text.clone().unwrap_or_default());
            if self.filters.0.get(index).map(FilterValue::kind) != Some(kind) {
                let value = self.filter_value(index, filter, &active.columns, window, cx);
                match self.filters.0.get_mut(index) {
                    Some(known) => *known = value,
                    None => self.filters.0.push(value),
                }
                continue;
            }
            match &self.filters.0[index] {
                FilterValue::Text { input, .. } => {
                    let is_typing = input.focus_handle(cx).is_focused(window);
                    if !is_typing && input.read(cx).value() != text {
                        input.update(cx, |input, cx| input.set_value(text, window, cx));
                    }
                }
                FilterValue::Tag(picker) => {
                    picker.update(cx, |picker, cx| picker.set_value(text, cx));
                }
                FilterValue::None => {}
            }
        }
    }

    fn filter_value(
        &self,
        index: usize,
        filter: &DatabaseFilter,
        columns: &[DatabaseColumn],
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> FilterValue {
        let text = SharedString::from(filter.value_text.clone().unwrap_or_default());
        match value_kind(filter, columns) {
            ValueKind::None => FilterValue::None,
            ValueKind::Text => {
                let input = cx.new(|cx| {
                    InputState::new(window, cx)
                        .placeholder(t!("collections.filter.valuePlaceholder"))
                        .default_value(text)
                });
                let changes = cx.subscribe(&input, move |panel, input, event, cx| match event {
                    InputEvent::Change => {
                        let value = input.read(cx).value();
                        panel.set_filter_value(index, value.to_string(), Vec::new(), cx);
                    }
                    _ => cx.notify(),
                });
                FilterValue::Text {
                    input,
                    _changes: changes,
                }
            }
            ValueKind::Tag => {
                let context = self.collections.read(cx).context().clone();
                let panel = cx.entity().downgrade();
                FilterValue::Tag(cx.new(|cx| {
                    TagPicker::new(&context, text, window, cx)
                        .titled(
                            t!("collections.filter.tagLabel"),
                            t!("collections.filter.tagDescription"),
                            t!("collections.filter.tagPlaceholder"),
                        )
                        .on_pick(move |tag, _, cx| {
                            let picked = panel.update(cx, |panel, cx| {
                                panel.set_filter_value(index, tag.clone(), vec![tag], cx);
                            });
                            if let Err(error) = picked {
                                tracing::debug!(%error, "the panel closed before a tag was picked");
                            }
                        })
                }))
            }
        }
    }

    fn set_filter_value(
        &self,
        index: usize,
        text: String,
        list: Vec<String>,
        cx: &mut Context<Self>,
    ) {
        self.change_filter(index, cx, move |filter| {
            filter.value_text = Some(text.clone());
            filter.value_list.clone_from(&list);
        });
    }
}

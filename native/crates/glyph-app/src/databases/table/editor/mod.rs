mod keys;
mod links;
mod panels;
mod render;
mod saving;

use std::rc::Rc;

use glyph_core::{
    api::{DatabaseCellValue, DatabaseColumn, DatabaseRow},
    dates::parse_display_date,
    note_properties::tags::{normalize_tag_token, tag_picker_options, tag_suggestions},
};
use gpui::{
    App, AppContext as _, Context, Entity, EventEmitter, Focusable as _, SharedString,
    Subscription, Window,
};

use self::links::{LinkMenu, link_options, linked_note_target, typed_link};
use super::values::{column_values, matching, unique_values};
use crate::{
    databases::state::Collections,
    t,
    ui::{DatePicker, DatePickerEvent, InputEvent, InputState},
};

const TEXT_SUGGESTIONS: usize = 6;
const TOKEN_SUGGESTIONS: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellEditorEvent {
    Saved,
    Closed,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Mode {
    Title,
    Text { links: bool },
    Date,
    Tags,
    List,
    LinkedNotes,
}

impl Mode {
    fn of(column: &DatabaseColumn) -> Self {
        let kind = column.property_kind.as_deref();
        match column.column_type.as_str() {
            "title" => Self::Title,
            "linked_notes" => Self::LinkedNotes,
            _ if column.is_tags() => Self::Tags,
            _ if matches!(kind, Some("relation" | "multi_select")) => Self::List,
            _ if kind == Some("date") => Self::Date,
            _ => Self::Text {
                links: column.column_type == "property" && matches!(kind, None | Some("text")),
            },
        }
    }

    fn holds_tokens(self) -> bool {
        matches!(self, Self::Tags | Self::List | Self::LinkedNotes)
    }

    fn completes_links(self) -> bool {
        matches!(self, Self::Text { links: true } | Self::LinkedNotes)
    }
}

pub struct CellEditor {
    collections: Entity<Collections>,
    path: String,
    column: Rc<DatabaseColumn>,
    mode: Mode,
    value: DatabaseCellValue,
    original: SharedString,
    input: Entity<InputState>,
    picker: Option<Entity<DatePicker>>,
    known: Vec<String>,
    links: LinkMenu,
    saving: usize,
    is_done: bool,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<CellEditorEvent> for CellEditor {}

impl CellEditor {
    pub fn holds_focus(&self, window: &Window, cx: &App) -> bool {
        let picker = self.picker.as_ref();
        self.input.focus_handle(cx).contains_focused(window, cx)
            || picker.is_some_and(|picker| picker.focus_handle(cx).contains_focused(window, cx))
    }

    pub fn new(
        collections: Entity<Collections>,
        row: &DatabaseRow,
        column: &Rc<DatabaseColumn>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let mode = Mode::of(column);
        let value = column.cell_value(row);
        let text = value.value_text.clone();
        let original = match mode.holds_tokens() {
            true => String::new(),
            false => text.unwrap_or_else(|| value.value_list.join(", ")),
        };
        let known = match mode {
            Mode::Title => Vec::new(),
            _ => column_values(collections.read(cx).rows().items(), column),
        };
        let placeholder = match mode {
            _ if !value.value_list.is_empty() => SharedString::default(),
            Mode::Tags => t!("collections.cell.addOrChooseTag"),
            Mode::List | Mode::LinkedNotes => t!("collections.cell.addOrChooseValue"),
            _ => SharedString::default(),
        };
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(placeholder)
                .default_value(original)
        });
        let original = input.read(cx).value();
        let picker = (mode == Mode::Date).then(|| {
            let date = parse_display_date(&original);
            cx.new(|cx| DatePicker::new(date, cx).removable())
        });
        let mut subscriptions = vec![
            cx.subscribe_in(&input, window, |editor, _, event, window, cx| match event {
                InputEvent::Change => editor.typed(cx),
                InputEvent::Blur => editor.leave(window, cx),
                _ => {}
            }),
            cx.observe(&collections, |editor, _, cx| editor.follow_row(cx)),
        ];
        match &picker {
            Some(picker) => {
                let focus = picker.focus_handle(cx);
                subscriptions.push(cx.subscribe(picker, |editor, _, event, cx| {
                    let date = match event {
                        DatePickerEvent::Selected(date) => date.format("%Y-%m-%d").to_string(),
                        DatePickerEvent::Removed => String::new(),
                    };
                    editor.commit_text(date, cx);
                }));
                subscriptions.push(cx.on_blur(&focus, window, |editor, _, cx| editor.close(cx)));
                focus.focus(window, cx);
            }
            None => {
                input.update(cx, |input, cx| {
                    input.focus(window, cx);
                    if !mode.holds_tokens() {
                        input.select_all(window, cx);
                    }
                });
                subscriptions.push(Self::listen_for_keys(window, cx));
            }
        }
        Self {
            collections,
            path: row.note_path.clone(),
            column: column.clone(),
            mode,
            value,
            original,
            input,
            picker,
            known,
            links: LinkMenu::default(),
            saving: 0,
            is_done: false,
            _subscriptions: subscriptions,
        }
    }

    fn draft(&self, cx: &Context<Self>) -> String {
        self.input.read(cx).value().to_string()
    }

    fn follow_row(&mut self, cx: &mut Context<Self>) {
        if self.saving > 0 {
            return;
        }
        let row = self.collections.read(cx).rows().find(&self.path);
        let Some(value) = row.map(|row| self.column.cell_value(row)) else {
            return;
        };
        if self.value != value {
            self.value = value;
            cx.notify();
        }
    }

    fn typed(&mut self, cx: &mut Context<Self>) {
        cx.notify();
        if !self.mode.completes_links() {
            return;
        }
        let input = self.input.read(cx);
        let Some((range, query)) = typed_link(&input.value(), input.cursor()) else {
            self.links = LinkMenu::default();
            return;
        };
        self.links.range = range;
        let context = self.collections.read(cx).context().clone();
        let notes_only = self.mode == Mode::LinkedNotes;
        let found = context.run(cx, move |core, window| {
            link_options(core, window, &query, notes_only)
        });
        self.links.search = Some(cx.spawn(async move |editor, cx| {
            let found = found.await;
            let shown = editor.update(cx, |editor, cx| {
                editor.links.options = found.unwrap_or_else(|error| {
                    tracing::warn!(%error, "could not suggest notes to link");
                    Vec::new()
                });
                editor.links.active = 0;
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the cell closed before its links were found");
            }
        }));
    }

    fn token(&self, text: &str) -> Option<String> {
        match self.mode {
            Mode::Tags => normalize_tag_token(text),
            Mode::LinkedNotes => Some(linked_note_target(text)).filter(|text| !text.is_empty()),
            _ => Some(text.trim().to_owned()).filter(|text| !text.is_empty()),
        }
    }

    fn suggestions(&self, cx: &Context<Self>) -> Vec<String> {
        let draft = self.input.read(cx).value();
        let selected = &self.value.value_list;
        match self.mode {
            Mode::Title | Mode::Date => Vec::new(),
            Mode::Text { .. } => {
                let taken = [draft.to_string()];
                matching(self.known.clone(), &taken, &draft, TEXT_SUGGESTIONS)
            }
            Mode::List | Mode::LinkedNotes => {
                matching(self.known.clone(), selected, &draft, TOKEN_SUGGESTIONS)
            }
            Mode::Tags => {
                let context = self.collections.read(cx).context();
                let available = context.tags.read(cx).tags();
                let mut tags = tag_suggestions(available, selected, &draft, TOKEN_SUGGESTIONS);
                if tags.is_empty() {
                    let limit = TOKEN_SUGGESTIONS + selected.len();
                    tags = tag_picker_options(available, &draft, limit);
                }
                let known = self.known.iter().filter_map(|tag| normalize_tag_token(tag));
                let tags = tags.into_iter().map(|tag| tag.tag);
                let taken: Vec<_> = selected
                    .iter()
                    .filter_map(|tag| normalize_tag_token(tag))
                    .collect();
                let query = normalize_tag_token(&draft).unwrap_or_default();
                let offered = unique_values(tags.chain(known));
                matching(offered, &taken, &query, TOKEN_SUGGESTIONS)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::databases::testing::column;

    #[test]
    fn each_property_kind_gets_its_own_editor() {
        let mode = |kind| Mode::of(&column("field", kind));
        assert_eq!(mode("text"), Mode::Text { links: true });
        assert_eq!(mode("url"), Mode::Text { links: false });
        assert_eq!(mode("number"), Mode::Text { links: false });
        assert_eq!(mode("date"), Mode::Date);
        assert_eq!(mode("tags"), Mode::Tags);
        assert_eq!(mode("multi_select"), Mode::List);
    }
}

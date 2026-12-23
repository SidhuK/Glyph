use std::rc::Rc;

use gpui::{AppContext as _, Context, Focusable as _, IntoElement as _, Window, prelude::*, px};
use markraft_core::{EditorState, Selection, TransactionSpec};

use super::{
    Popup,
    options::{ChoiceOption, OptionChosen, OptionMenu},
};
use crate::{
    editor::{
        NoteEditor,
        edits::{
            FieldKey, LineEdit, find_field, remove_field, retype, set_task_status, write_field,
        },
        present::TaskMark,
        suggest::TaskField,
        text::markdown,
        widgets::status_mark,
    },
    i18n::translate,
    theme::ActiveTheme as _,
    ui::{DatePicker, DatePickerEvent, FloatingSurface, Priority, PriorityGlyph},
};
use glyph_core::dates::{iso_date, parse_iso_date};

const PRIORITIES: [(&str, Priority, &str); 5] = [
    ("highest", Priority::Urgent, "!!!!"),
    ("high", Priority::High, "!!!"),
    ("medium", Priority::Medium, "!!"),
    ("low", Priority::Low, "!"),
    ("lowest", Priority::Low, "lowest"),
];
const STATUSES: [(&str, TaskMark, &str); 4] = [
    (" ", TaskMark::Open, "todo"),
    ("/", TaskMark::Started, "in_progress"),
    ("x", TaskMark::Done, "done"),
    ("-", TaskMark::Cancelled, "cancelled"),
];
const MOVED: [&str; 2] = ["Moved to", "Moved from"];

struct TaskLine {
    before: usize,
    start: usize,
    text: String,
    limit: usize,
    status: char,
}

fn moved_marker(text: &str) -> usize {
    let found = MOVED
        .iter()
        .flat_map(|marker| ["**", "__"].map(|mark| text.find(&format!("{mark}{marker}"))));
    found.flatten().min().unwrap_or(text.len())
}

fn task_line(state: &EditorState, at: usize) -> Option<TaskLine> {
    let types = markdown::types();
    let here = state.doc().resolve(at).ok()?;
    let depth = (1..=here.depth())
        .rev()
        .find(|depth| Some(here.node(*depth).type_id()) == types.task_item)?;
    let task = here.node(depth);
    let line = task.children().next()?;
    if !state.schema().node_type(line.type_id()).is_textblock() {
        return None;
    }
    let before = here.before(depth);
    let start = before + 2;
    let end = start + line.content_size();
    let text = state.doc().text_between(
        state.schema(),
        start,
        end,
        None,
        Some(&|_| "\u{fffc}".to_owned()),
    );
    let status = task
        .attrs()
        .get("status")
        .and_then(|status| status.as_str());
    Some(TaskLine {
        before,
        start,
        limit: moved_marker(&text),
        status: status
            .and_then(|status| status.chars().next())
            .unwrap_or(' '),
        text,
    })
}

impl NoteEditor {
    pub(in crate::editor) fn edit_field(
        &mut self,
        field: TaskField,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = &self.view else {
            return;
        };
        let (state, at) = {
            let view = view.read(cx);
            (view.state().clone(), view.head())
        };
        let Some(line) = task_line(&state, at) else {
            return;
        };
        let popup = match field {
            TaskField::Due => self.due_popup(&line, at, query, window, cx),
            TaskField::Priority => self.priority_popup(&line, at, query, window, cx),
            TaskField::Status => self.status_popup(&line, at, query, window, cx),
        };
        self.show_popup(popup, window, cx);
    }

    fn due_popup(
        &self,
        line: &TaskLine,
        at: usize,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Popup {
        let due = find_field(&line.text, line.limit, FieldKey::Due);
        let due = due.and_then(|due| parse_iso_date(due.value.trim()));
        let picker = cx.new(|cx| {
            let mut picker = DatePicker::new(due, cx);
            if due.is_some() {
                picker = picker.removable();
            }
            picker.set_query(query, cx);
            picker
        });
        let focus = picker.focus_handle(cx);
        let events = cx.subscribe_in(&picker, window, move |note, _, event, window, cx| {
            let plan = |text: &str, limit| match event {
                DatePickerEvent::Selected(date) => {
                    Some(write_field(text, limit, FieldKey::Due, &iso_date(*date)))
                }
                DatePickerEvent::Removed => remove_field(text, limit, FieldKey::Due),
            };
            note.edit_task_line(at, plan, window, cx);
        });
        let framed = cx.new(|_| Framed(picker));
        Popup {
            view: framed.into(),
            focus,
            at: at..at,
            _events: vec![events],
        }
    }

    fn priority_popup(
        &self,
        line: &TaskLine,
        at: usize,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Popup {
        let current = find_field(&line.text, line.limit, FieldKey::Priority);
        let current = current.map(|field| field.value.trim().to_lowercase());
        let options = PRIORITIES.map(|(id, priority, keyword)| ChoiceOption {
            id,
            label: translate(&format!("editor:taskFields.priority.{id}"), None, &[]),
            mark: Rc::new(move |_| PriorityGlyph::new(Some(priority)).into_any_element()),
            hint: None,
            selected: current.as_deref() == Some(id),
            keywords: vec![id, keyword],
        });
        self.option_popup(
            options.into(),
            at,
            query,
            window,
            cx,
            |note, id, at, window, cx| {
                let plan =
                    |text: &str, limit| Some(write_field(text, limit, FieldKey::Priority, id));
                note.edit_task_line(at, plan, window, cx);
            },
        )
    }

    fn status_popup(
        &self,
        line: &TaskLine,
        at: usize,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Popup {
        let current = line.status.to_ascii_lowercase();
        let known = STATUSES.iter().any(|(id, ..)| id.starts_with(current));
        let options = STATUSES.map(|(id, mark, name)| ChoiceOption {
            id,
            label: translate(&format!("editor:taskFields.status.{name}"), None, &[]),
            mark: Rc::new(move |cx| {
                let theme = cx.theme();
                status_mark(mark, theme.scale.icon.md, theme).into_any_element()
            }),
            hint: Some(format!("[{id}]").into()),
            selected: id.starts_with(current) || (!known && id == " "),
            keywords: match name {
                "in_progress" => vec!["in progress", id],
                name => vec![name, id],
            },
        });
        self.option_popup(
            options.into(),
            at,
            query,
            window,
            cx,
            |note, id, at, window, cx| {
                let status = id.chars().next().unwrap_or(' ');
                note.close_popup(window, cx);
                note.apply(cx, |state| {
                    set_task_status(state, task_line(state, at)?.before, status)
                });
            },
        )
    }

    fn option_popup(
        &self,
        options: Vec<ChoiceOption>,
        at: usize,
        query: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, &'static str, usize, &mut Window, &mut Context<Self>) + 'static,
    ) -> Popup {
        let menu = cx.new(|cx| OptionMenu::new(options, query, cx));
        let events = cx.subscribe_in(
            &menu,
            window,
            move |note, _, event: &OptionChosen, window, cx| {
                chosen(note, event.0, at, window, cx);
            },
        );
        Popup {
            focus: menu.focus_handle(cx),
            view: menu.into(),
            at: at..at,
            _events: vec![events],
        }
    }

    fn edit_task_line(
        &mut self,
        at: usize,
        plan: impl FnOnce(&str, usize) -> Option<LineEdit>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.close_popup(window, cx);
        self.edit_view(cx, |view, cx| {
            let Some(line) = task_line(view.state(), at) else {
                return;
            };
            let Some(edit) = plan(&line.text, line.limit) else {
                return;
            };
            let place = |bytes: usize| line.start + line.text[..bytes].chars().count();
            let (from, to) = (place(edit.range.start), place(edit.range.end));
            let grown = edit.text.chars().count();
            let caret = match at {
                at if at <= from => at,
                at if at >= to => at + grown - (to - from),
                _ => from + grown,
            };
            view.begin_undo_group();
            retype(view, from, to, &edit.text, cx);
            view.dispatch(
                [TransactionSpec::new().selection(Selection::cursor(caret))],
                cx,
            );
            view.end_undo_group();
        });
    }
}

struct Framed(gpui::Entity<DatePicker>);

impl Render for Framed {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl gpui::IntoElement {
        FloatingSurface::new()
            .fades_in()
            .p(px(4.))
            .child(self.0.clone())
    }
}

#[cfg(test)]
mod tests {
    use super::{moved_marker, task_line};
    use crate::editor::edits::testing::state;

    #[test]
    fn a_task_line_is_found_from_inside_it() {
        let state = state("- [/] Pay **ren@t** [due:: 2026-01-02]\n  - [ ] child");
        let head = state.selection().head(state.doc());
        let line = task_line(&state, head).unwrap();
        assert_eq!(line.text, "Pay **rent** [due:: 2026-01-02]");
        assert_eq!(line.status, '/');
        assert_eq!(moved_marker("a **Moved to [[b]]**"), 2);
    }
}

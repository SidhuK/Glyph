mod bar;
mod jump;

use gpui::{
    App, AppContext as _, Context, Entity, Focusable as _, KeyBinding, Keystroke, SharedString,
    Subscription, Window, actions,
};
use gpui_component::input::{InputEvent, InputState};
use markraft_core::{Selection, TransactionSpec};
use markraft_gpui::FindQuery;

use super::{EditorMode, NoteEditor};
use crate::{
    commands::EDITOR_CONTEXT,
    shell::SearchJump,
    t,
    ui::{Toast, ToastKind, input_keys},
};

const LONGEST_SELECTION: usize = 120;

actions!(note_find, [Find, FindAndReplace, FindNext, FindPrevious]);

pub fn init(cx: &mut App) {
    let context = Some(EDITOR_CONTEXT);
    cx.bind_keys([
        KeyBinding::new("cmd-f", Find, context),
        KeyBinding::new("cmd-alt-f", FindAndReplace, context),
        KeyBinding::new("cmd-g", FindNext, context),
        KeyBinding::new("cmd-shift-g", FindPrevious, context),
    ]);
}

pub struct FindBar {
    query: Entity<InputState>,
    replacement: Entity<InputState>,
    replacing: bool,
    jump: Option<SearchJump>,
    _events: Vec<Subscription>,
}

fn step_key(
    note: &mut NoteEditor,
    key: &Keystroke,
    _: &mut Window,
    cx: &mut Context<NoteEditor>,
) -> bool {
    let steps = key.key == "g" && key.modifiers.platform;
    let is_plain = !key.modifiers.alt && !key.modifiers.control;
    if steps && is_plain {
        note.step_match(!key.modifiers.shift, cx);
    }
    steps && is_plain
}

fn selected_words(text: &str) -> Option<String> {
    let words = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let fits = !words.is_empty() && words.chars().count() <= LONGEST_SELECTION;
    fits.then_some(words)
}

impl FindBar {
    fn new(query: &str, window: &mut Window, cx: &mut Context<NoteEditor>) -> Self {
        let query = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(t!("editor:find.placeholder"))
                .default_value(query.to_owned())
        });
        let replacement = cx.new(|cx| {
            InputState::new(window, cx).placeholder(t!("editor:find.replacePlaceholder"))
        });
        let events = vec![
            cx.subscribe(&query, |note, _, event: &InputEvent, cx| match event {
                InputEvent::Change => {
                    if let Some(bar) = &mut note.find {
                        bar.jump = None;
                    }
                    note.search(cx);
                }
                InputEvent::PressEnter { shift, .. } => note.step_match(!shift, cx),
                _ => {}
            }),
            cx.subscribe_in(
                &replacement,
                window,
                |note, _, event: &InputEvent, window, cx| {
                    if let InputEvent::PressEnter { secondary, .. } = event {
                        note.replace_matches(*secondary, window, cx);
                    }
                },
            ),
            input_keys(&query, window, cx, step_key),
            input_keys(&replacement, window, cx, step_key),
        ];
        Self {
            query,
            replacement,
            replacing: false,
            jump: None,
            _events: events,
        }
    }
}

impl NoteEditor {
    pub(in crate::editor) fn open_find(
        &mut self,
        replacing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = self
            .view
            .as_ref()
            .and_then(|view| selected_words(&view.read(cx).find_selection_query()?));
        self.show_find(selected.as_deref(), window, cx);
        if let Some(bar) = &mut self.find {
            bar.replacing = replacing && self.mode != EditorMode::Preview;
        }
        self.search(cx);
    }

    fn show_find(&mut self, query: Option<&str>, window: &mut Window, cx: &mut Context<Self>) {
        let bar = match self.find.take() {
            Some(bar) => {
                if let Some(query) = query {
                    bar.query.update(cx, |input, cx| {
                        input.set_value(query.to_owned(), window, cx);
                    });
                }
                bar
            }
            None => FindBar::new(query.unwrap_or_default(), window, cx),
        };
        window.focus(&bar.query.focus_handle(cx), cx);
        bar.query
            .update(cx, |input, cx| input.select_all(window, cx));
        self.find = Some(bar);
        self.apply_look(window, cx);
        cx.notify();
    }

    pub(super) fn close_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.find.take().is_none() {
            return;
        }
        self.mark(SharedString::default(), cx);
        self.apply_look(window, cx);
        self.focus_text(window, cx);
        cx.notify();
    }

    pub(super) fn jump_to(
        &mut self,
        jump: SearchJump,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.show_find(Some(&jump.query.clone()), window, cx);
        if let Some(bar) = &mut self.find {
            bar.jump = Some(jump);
        }
        self.search(cx);
    }

    fn mark(&mut self, query: SharedString, cx: &mut Context<Self>) {
        if let Some(view) = &self.view {
            view.update(cx, |view, cx| {
                view.set_find_query(FindQuery::from(query.to_string()), cx);
            });
        }
    }

    pub(super) fn search(&mut self, cx: &mut Context<Self>) {
        let Some(bar) = &self.find else {
            let highlight = self.options.highlight.clone();
            if !highlight.is_empty() {
                self.mark(highlight, cx);
            }
            return;
        };
        let query = bar.query.read(cx).value();
        let Some(jump) = bar.jump.clone().filter(|jump| jump.query == query) else {
            self.mark(query, cx);
            return;
        };
        let Some(view) = self.view.clone() else {
            return;
        };
        let steps = if self.mode.is_raw() {
            let seen = jump.match_index as usize;
            match self.session.read(cx).text() {
                Ok(text) => jump::raw_match(&text, &jump.query, seen),
                Err(_) => seen,
            }
        } else {
            jump.match_index as usize
        };
        view.update(cx, |view, cx| {
            view.dispatch([TransactionSpec::new().selection(Selection::cursor(1))], cx);
            view.set_find_query(FindQuery::from(query.to_string()), cx);
            if steps < view.find_status().total {
                (0..steps).for_each(|_| view.find_next(cx));
            }
        });
    }

    pub(super) fn step_match(&mut self, forward: bool, cx: &mut Context<Self>) {
        let Some(bar) = &mut self.find else {
            cx.propagate();
            return;
        };
        bar.jump = None;
        if let Some(view) = &self.view {
            view.update(cx, |view, cx| {
                if forward {
                    view.find_next(cx);
                } else {
                    view.find_previous(cx);
                }
            });
        }
        cx.notify();
    }

    #[cfg(test)]
    pub(in crate::editor) fn focus_replacement(&self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(bar) = &self.find {
            window.focus(&bar.replacement.focus_handle(cx), cx);
        }
    }

    fn replace_matches(&mut self, every: bool, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(bar), Some(view)) = (&self.find, self.view.clone()) else {
            return;
        };
        if !self.can_edit() {
            return;
        }
        let text = bar.replacement.read(cx).value();
        let skipped = view.update(cx, |view, cx| {
            if every {
                view.replace_all_find(&text, cx).skipped
            } else {
                let found = view.find_status().current.is_some();
                usize::from(found && !view.replace_current_find(&text, cx))
            }
        });
        if skipped > 0 {
            let title = t!("editor:find.notReplaced", count = skipped);
            Toast::new(ToastKind::Error, title).show(window, cx);
        }
        self.report_refusal(window, cx);
        cx.notify();
    }
}

#[cfg(test)]
mod tests {
    use super::selected_words;

    #[test]
    fn only_a_short_selection_becomes_the_query() {
        assert_eq!(
            selected_words(" two\n words ").as_deref(),
            Some("two words")
        );
        assert_eq!(selected_words("  "), None);
        assert_eq!(selected_words(&"a".repeat(121)), None);
    }
}

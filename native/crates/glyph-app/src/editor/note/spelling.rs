use std::{ops::Range, rc::Rc, sync::Arc, time::Duration};

use gpui::{Context, Task};
use markraft_core::projection::Projection;
use markraft_gpui::{ContextRequest, EditorView};

use super::NoteEditor;
use crate::{
    editor::EditorMode,
    platform::{SpellChecker, spell_checker},
};

const CHECK_DELAY: Duration = Duration::from_millis(300);

struct Checked {
    projection: Arc<Projection>,
    lines: Range<usize>,
    typing: Option<usize>,
}

pub(super) struct Spelling {
    checker: Option<Rc<dyn SpellChecker>>,
    checked: Option<Checked>,
    task: Option<Task<()>>,
}

#[derive(Clone)]
pub(super) struct Misspelling {
    pub line: ContextRequest,
    pub text: String,
    pub word: Range<usize>,
}

impl Misspelling {
    pub fn written(&self) -> String {
        let word = self.text.chars().skip(self.word.start);
        word.take(self.word.len()).collect()
    }
}

struct Found {
    source: Range<usize>,
    misspelling: Misspelling,
}

fn misspelled(checker: &dyn SpellChecker, view: &EditorView, line: Range<usize>) -> Vec<Found> {
    let Some(request) = view.context_source_range_snapshot(line) else {
        return Vec::new();
    };
    let Some(mapped) = view.context_text_mapping(&request) else {
        return Vec::new();
    };
    checker
        .misspelled(&mapped.text)
        .into_iter()
        .filter_map(|word| {
            let narrowed = view.context_text_range(&request, word.clone())?;
            view.context_is_prose(&narrowed).then(|| Found {
                source: narrowed.text_range(),
                misspelling: Misspelling {
                    line: request.clone(),
                    text: mapped.text.clone(),
                    word,
                },
            })
        })
        .collect()
}

fn visible_lines(view: &EditorView) -> Range<usize> {
    let placed = view.placed_text();
    let first = placed.iter().map(|line| line.index).min().unwrap_or(0);
    let last = placed.iter().map(|line| line.index + 1).max();
    first..last.unwrap_or(first)
}

impl Spelling {
    pub fn new() -> Self {
        Self {
            checker: spell_checker(),
            checked: None,
            task: None,
        }
    }
}

impl NoteEditor {
    fn checks_spelling(&self) -> Option<Rc<dyn SpellChecker>> {
        let writes = self.mode == EditorMode::Edit && !self.options.read_only;
        let wanted = writes && self.settings.spell_check;
        self.spelling.checker.clone().filter(|_| wanted)
    }

    pub(super) fn recheck_spelling(&mut self, cx: &mut Context<Self>) {
        self.spelling.checked = None;
        self.watch_spelling(cx);
    }

    pub(super) fn watch_spelling(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.view.clone() else {
            return;
        };
        if self.checks_spelling().is_none() {
            self.spelling.task = None;
            if self.spelling.checked.take().is_some() {
                view.update(cx, |view, cx| view.set_text_diagnostics(Vec::new(), cx));
            }
            return;
        }
        let current = self.spelling.checked.as_ref().is_some_and(|checked| {
            let view = view.read(cx);
            Arc::ptr_eq(&checked.projection, &view.projection())
                && checked.typing.is_none_or(|typing| typing == view.head())
                && checked.lines == visible_lines(view)
        });
        if current {
            return;
        }
        self.spelling.task = Some(cx.spawn(async move |note, cx| {
            cx.background_executor().timer(CHECK_DELAY).await;
            note.update(cx, |note, cx| note.check_spelling(cx)).ok();
        }));
    }

    fn check_spelling(&mut self, cx: &mut Context<Self>) {
        let (Some(checker), Some(view)) = (self.checks_spelling(), self.view.clone()) else {
            return;
        };
        let (checked, ranges) = {
            let view = view.read(cx);
            let projection = view.projection();
            let lines = visible_lines(view);
            let head = view.head();
            let mut typing = None;
            let mut ranges = Vec::new();
            for index in lines.clone() {
                let Some(line) = projection.line(index) else {
                    continue;
                };
                for found in misspelled(checker.as_ref(), view, line.from()..line.to()) {
                    if found.source.end == head {
                        typing = Some(head);
                    } else {
                        ranges.push(found.source);
                    }
                }
            }
            let checked = Checked {
                projection,
                lines,
                typing,
            };
            (checked, ranges)
        };
        self.spelling.checked = Some(checked);
        view.update(cx, |view, cx| view.set_text_diagnostics(ranges, cx));
    }

    pub(super) fn misspelling_at(
        &self,
        position: usize,
        cx: &Context<Self>,
    ) -> Option<(Misspelling, Vec<String>)> {
        let checker = self.checks_spelling()?;
        let view = self.view.as_ref()?.read(cx);
        let projection = view.projection();
        let line = projection.line(projection.line_at(position)?)?;
        let found = misspelled(checker.as_ref(), view, line.from()..line.to())
            .into_iter()
            .find(|found| (found.source.start..=found.source.end).contains(&position))?;
        let Misspelling { text, word, .. } = &found.misspelling;
        let guesses = checker.guesses(text, word.clone());
        Some((found.misspelling, guesses))
    }

    pub(super) fn accept_word(&mut self, word: &str, always: bool, cx: &mut Context<Self>) {
        if let Some(checker) = &self.spelling.checker {
            match always {
                true => checker.learn(word),
                false => checker.ignore(word),
            }
        }
        self.recheck_spelling(cx);
    }

    #[cfg(test)]
    pub(super) fn use_spell_checker(
        &mut self,
        checker: Rc<dyn SpellChecker>,
        cx: &mut Context<Self>,
    ) {
        self.spelling.checker = Some(checker);
        self.recheck_spelling(cx);
    }
}

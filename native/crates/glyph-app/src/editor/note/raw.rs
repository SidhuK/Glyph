use std::rc::Rc;

use gpui::{Context, Entity, Pixels, Point};
use markraft_gpui::{EditorView, ExtensionHandle};

use super::{NoteEditor, target::Target};
use crate::{
    editor::{
        present::Metrics,
        raw::{Page, RawMark, RawPresenter, RawTyping, mark_under, set_task},
        vim::{Painted, VimState},
    },
    theme::Theme,
};

pub(super) struct RawView {
    presenter: Rc<RawPresenter>,
    vim: Option<ExtensionHandle>,
    _typing: ExtensionHandle,
}

fn address(source: &str) -> &str {
    let inner = match source.rfind("](") {
        Some(middle) => &source[middle + 2..source.len() - 1],
        None => source,
    };
    match inner.strip_prefix('<') {
        Some(rest) => rest.split('>').next().unwrap_or_default(),
        None => inner.split_whitespace().next().unwrap_or_default(),
    }
}

impl RawView {
    pub(super) fn new(
        view: &Entity<EditorView>,
        theme: Theme,
        metrics: Metrics,
        cx: &mut Context<NoteEditor>,
    ) -> Self {
        let presenter = Rc::new(RawPresenter::new(theme, metrics));
        let shown = presenter.clone();
        let typing = view.update(cx, |view, cx| {
            view.set_presenter(Some(shown), cx);
            view.add_extension(RawTyping::default(), cx)
        });
        Self {
            presenter,
            vim: None,
            _typing: typing,
        }
    }

    pub(super) fn set_look(
        &mut self,
        view: &Entity<EditorView>,
        theme: Theme,
        metrics: Metrics,
        state: &VimState,
        cx: &mut Context<NoteEditor>,
    ) {
        let vim = metrics.settings.vim;
        if vim != self.vim.is_some() {
            self.vim =
                vim.then(|| view.update(cx, |view, cx| view.add_extension(state.extension(), cx)));
        }
        self.presenter.set_look(theme, metrics);
    }

    pub(super) fn paint_vim(&self, painted: Painted) {
        self.presenter.paint_vim(painted);
    }

    pub(super) fn target_at(
        &self,
        view: &EditorView,
        point: Point<Pixels>,
        links: bool,
    ) -> Option<Target> {
        let projection = view.projection();
        let position = view.position_at(point);
        let index = projection.line_at(position)?;
        let line = projection.line(index)?;
        let own = line.byte_range();
        let text = projection.plain_text();
        let chars = |bytes: usize| line.from() + text[own.start..bytes].chars().count();
        let scan = self.presenter.scan();
        let under = [position, position.saturating_sub(1)];
        let (mark, bytes) = under.into_iter().find_map(|position| {
            let before = position.checked_sub(line.from())?;
            let byte = text[own.clone()].char_indices().nth(before)?.0 + own.start;
            let (mark, bytes) = mark_under(&scan, byte, &own)?;
            let shown = view.bounds_of(chars(bytes.start)..chars(bytes.end))?;
            shown.contains(&point).then_some((mark, bytes))
        })?;
        let source = &text[bytes];
        match mark {
            RawMark::Task(_) => Some(Target::RawTask(index)),
            RawMark::Tag => Some(Target::Token(source.to_owned())),
            RawMark::Footnote => counterpart(text, own.start, source)
                .and_then(|byte| {
                    let line = projection.lines().iter().find(|line| {
                        line.byte_range().start <= byte && byte <= line.byte_range().end
                    })?;
                    let start = line.byte_range().start;
                    Some(line.from() + text[start..byte].chars().count())
                })
                .map(Target::Footnote),
            RawMark::Wiki { .. } if links => {
                let inner = source.trim_start_matches('!').trim_matches(['[', ']']);
                let target = inner.split('|').next().unwrap_or_default().trim();
                Some(Target::WikiLink(target.to_owned()))
            }
            RawMark::Link | RawMark::BareLink if links => {
                let href = address(source).to_owned();
                let start = chars(own.start);
                (!href.is_empty()).then_some(Target::Link {
                    href,
                    address: start..start,
                })
            }
            _ => None,
        }
    }
}

fn counterpart(text: &str, line_start: usize, mark: &str) -> Option<usize> {
    let definition = format!("{mark}:");
    let here = text[line_start..].trim_start().starts_with(&definition);
    let mut found = text.match_indices(mark).map(|(at, _)| at);
    found.find(|at| {
        let starts_line = text[..*at]
            .rsplit('\n')
            .next()
            .is_some_and(|before| before.trim().is_empty());
        let defines = starts_line && text[*at..].starts_with(&definition);
        defines != here
    })
}

impl NoteEditor {
    pub(super) fn turn_raw_task(&mut self, line: usize, cx: &mut Context<Self>) {
        self.edit_view(cx, |view, cx| {
            let state = view.state().clone();
            let page = Page::of(&state, view.projection());
            let spec = set_task(&page, line).and_then(|edit| edit.spec(&state, &page));
            if let Some(spec) = spec {
                view.dispatch([spec], cx);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::{address, counterpart};

    #[test]
    fn a_raw_link_gives_its_address() {
        assert_eq!(address("[a](<b.md> \"t\")"), "b.md");
        assert_eq!(address("https://a.b"), "https://a.b");
        assert_eq!(address("<https://a.b>"), "https://a.b");
    }

    #[test]
    fn a_footnote_finds_its_other_end() {
        let text = "see [^1] now\n\n[^1]: note";
        assert_eq!(counterpart(text, 0, "[^1]"), Some(14));
        assert_eq!(counterpart(text, 14, "[^1]"), Some(4));
    }
}

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use gpui::{App, AppContext as _, Bounds, Entity, Pixels, WeakEntity, Window, px};
use markraft_gpui::{AssetLoader, EditorStyle, EditorView, PlacedLine, Setup, Widget};

use super::{Frame, callouts, tasks};
use crate::{
    editor::{
        messages::editor_messages,
        note::NoteEditor,
        present::{Facts, GlyphPresenter, Metrics, WidgetSource, editor_style},
        text::markdown,
    },
    i18n::{Language, current_language},
    theme::Theme,
};

const MEASURED: Pixels = px(4000.);
const KEPT: usize = 128;
const GUESSED_LINES: usize = 12;

struct Excerpt {
    view: Entity<EditorView>,
    presenter: Rc<GlyphPresenter>,
    metrics: Metrics,
    language: Language,
    height: Option<Pixels>,
}

#[derive(Clone, Default)]
pub struct Excerpts(Rc<RefCell<HashMap<String, Excerpt>>>);

struct ExcerptWidgets {
    note: WeakEntity<NoteEditor>,
}

impl WidgetSource for ExcerptWidgets {
    fn replaced_height(&self, _: &Facts, _: usize) -> Option<Pixels> {
        None
    }

    fn widgets(
        &self,
        facts: &Facts,
        lines: &[PlacedLine],
        column: Bounds<Pixels>,
        view: &Entity<EditorView>,
        window: &mut Window,
        cx: &mut App,
    ) -> Vec<Widget> {
        let Some(note) = self.note.upgrade() else {
            return Vec::new();
        };
        let frame = Frame {
            facts,
            lines,
            column,
            view,
            note: &note,
        };
        let mut widgets = tasks::checkboxes(&frame, window, cx);
        widgets.extend(callouts::icons(&frame));
        widgets
    }
}

fn excerpt_style(theme: &Theme, metrics: &Metrics) -> EditorStyle {
    EditorStyle {
        trailing: px(0.),
        ..editor_style(theme, metrics)
    }
}

impl Excerpt {
    fn new(
        markdown: &str,
        theme: &Theme,
        metrics: Metrics,
        pictures: AssetLoader,
        note: WeakEntity<NoteEditor>,
        cx: &mut App,
    ) -> Result<Self, String> {
        let doc = markdown::parse(markdown)?;
        let presenter = Rc::new(GlyphPresenter::new(theme.clone(), metrics.clone()));
        presenter.set_widgets(Rc::new(ExcerptWidgets { note }));
        let shared = presenter.clone();
        let view = cx.new(|cx| {
            let setup = Setup::new(markdown::schema().clone())
                .types(markdown::types().clone())
                .extensions(markdown::extensions())
                .doc(doc);
            let mut view = EditorView::new(setup, cx)
                .with_style(excerpt_style(theme, &metrics))
                .with_messages(editor_messages());
            view.set_presenter(Some(shared), cx);
            view.set_image_loader(Some(pictures), cx);
            view.set_read_only(true, cx);
            view.set_exact_height(Some(MEASURED), cx);
            view
        });
        Ok(Self {
            view,
            presenter,
            metrics,
            language: current_language(),
            height: None,
        })
    }

    fn follow(&mut self, theme: &Theme, metrics: Metrics, cx: &mut App) {
        let dressed = self.presenter.facts().theme.colors.bg_primary == theme.colors.bg_primary;
        let language = current_language();
        if self.language != language {
            self.view
                .update(cx, |view, cx| view.set_messages(editor_messages(), cx));
            self.language = language;
        }
        if self.metrics == metrics && dressed {
            return;
        }
        self.presenter.set_look(theme.clone(), metrics.clone());
        self.view.update(cx, |view, cx| {
            view.set_style(excerpt_style(theme, &metrics), cx);
            view.refresh_presentation(cx);
        });
        self.metrics = metrics;
    }
}

impl Excerpts {
    pub fn height(&self, markdown: &str, facts: &Facts) -> Pixels {
        let held = self.0.borrow();
        let known = held.get(markdown).and_then(|excerpt| excerpt.height);
        known.unwrap_or_else(|| {
            let lines = markdown.lines().filter(|line| !line.trim().is_empty());
            facts.metrics.line_height * lines.count().clamp(1, GUESSED_LINES) as f32
        })
    }

    pub fn view(
        &self,
        markdown: &str,
        frame: &Frame<'_>,
        window: &mut Window,
        cx: &mut App,
    ) -> Result<Entity<EditorView>, String> {
        let metrics = frame.facts.metrics.flush();
        let theme = &frame.facts.theme;
        let mut held = self.0.borrow_mut();
        if held.len() > KEPT {
            held.clear();
        }
        if !held.contains_key(markdown) {
            let pictures = frame.note.read(cx).picture_loader(cx);
            let note = frame.note.downgrade();
            let excerpt = Excerpt::new(markdown, theme, metrics.clone(), pictures, note, cx)?;
            held.insert(markdown.to_owned(), excerpt);
        }
        let excerpt = held.get_mut(markdown).ok_or("the text was not kept")?;
        excerpt.follow(theme, metrics, cx);
        let view = excerpt.view.clone();
        drop(held);
        self.measure_after(markdown.to_owned(), frame, window);
        Ok(view)
    }

    fn measure_after(&self, markdown: String, frame: &Frame<'_>, window: &mut Window) {
        let held = self.clone();
        let note = frame.note.downgrade();
        window.on_next_frame(move |window, cx| {
            let changed = {
                let mut held = held.0.borrow_mut();
                let Some(excerpt) = held.get_mut(&markdown) else {
                    return;
                };
                let measured = excerpt.view.read(cx).content_height();
                let height = measured.map(|height| height.ceil());
                height.is_some() && std::mem::replace(&mut excerpt.height, height) != height
            };
            if changed {
                note.update(cx, |note, cx| note.refresh_presentation(cx))
                    .ok();
                window.refresh();
            }
        });
    }
}

use gpui::{
    AnyElement, App, AppContext as _, Context, Entity, FontWeight, IntoElement, KeyBinding,
    KeyDownEvent, Pixels, SharedString, Subscription, Window, actions, div, prelude::*, px,
    relative,
};
use gpui_component::input::{InputEvent, InputState};
use markraft_core::{Selection, TransactionSpec};
use markraft_gpui::{EditorEvent, FindQuery, ReplaceLines};
use markraft_vim::{Mode, VIM, ex};

use super::NoteEditor;
use crate::{t, theme::ActiveTheme as _, ui::bare_input};

const FIELD_HEIGHT: Pixels = px(20.);
const IDLE: Option<&str> = Some("Markraft && vim_mode == normal && !vim_pending");

actions!(
    glyph_vim,
    [
        VimPrompt,
        VimSearch,
        VimSearchBack,
        VimRepeat,
        VimRepeatBack
    ]
);

pub fn bind_keys(cx: &mut App) {
    cx.bind_keys([
        KeyBinding::new(":", VimPrompt, IDLE),
        KeyBinding::new("shift-;", VimPrompt, IDLE),
        KeyBinding::new("/", VimSearch, IDLE),
        KeyBinding::new("?", VimSearchBack, IDLE),
        KeyBinding::new("shift-/", VimSearchBack, IDLE),
        KeyBinding::new("n", VimRepeat, IDLE),
        KeyBinding::new("shift-n", VimRepeatBack, IDLE),
    ]);
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Prompt {
    Command,
    Search,
    SearchBack,
}

impl Prompt {
    fn sign(self) -> &'static str {
        match self {
            Self::Command => ":",
            Self::Search => "/",
            Self::SearchBack => "?",
        }
    }
}

struct Asking {
    prompt: Prompt,
    input: Entity<InputState>,
    _events: Subscription,
}

#[derive(Default)]
pub(super) struct VimBar {
    mode: Mode,
    asking: Option<Asking>,
    refusal: Option<SharedString>,
    last: Option<(String, bool)>,
}

#[derive(Debug, PartialEq, Eq)]
enum Line {
    Save,
    GoTo(usize),
    ClearSearch,
    Substitute(ex::Substitute),
    Unknown,
}

impl Line {
    fn read(text: &str) -> Self {
        let text = text.trim();
        if let Ok(line) = text.parse::<usize>() {
            return Self::GoTo(line.saturating_sub(1));
        }
        match text {
            "w" | "wa" | "write" | "x" | "wq" => Self::Save,
            "noh" | "nohl" | "nohlsearch" => Self::ClearSearch,
            _ => ex::substitute(text).map_or(Self::Unknown, Self::Substitute),
        }
    }
}

impl NoteEditor {
    pub(super) fn vim_event(&mut self, event: &EditorEvent) {
        if let EditorEvent::Extension { id, payload } = event
            && *id == VIM
            && let Some(mode) = payload.downcast_ref::<Mode>()
        {
            self.vim.mode = *mode;
            self.vim.refusal = None;
        }
    }

    fn vim_ask(&mut self, prompt: Prompt, window: &mut Window, cx: &mut Context<Self>) {
        let input = cx.new(|cx| InputState::new(window, cx));
        let events = cx.subscribe_in(&input, window, |note, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => note.vim_answer(window, cx),
            InputEvent::Blur => note.vim_dismiss(window, cx),
            _ => {}
        });
        input.update(cx, |input, cx| input.focus(window, cx));
        self.vim.refusal = None;
        self.vim.asking = Some(Asking {
            prompt,
            input,
            _events: events,
        });
        cx.notify();
    }

    fn vim_dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.vim.asking.take().is_some() {
            self.focus_text(window, cx);
            cx.notify();
        }
    }

    fn vim_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(asking) = &self.vim.asking else {
            return;
        };
        let prompt = asking.prompt;
        let text = asking.input.read(cx).value().to_string();
        self.vim_dismiss(window, cx);
        if text.is_empty() {
            return;
        }
        match prompt {
            Prompt::Command => self.vim_run(&text, window, cx),
            Prompt::Search | Prompt::SearchBack => {
                self.vim.last = Some((text, prompt == Prompt::Search));
                self.vim_repeat(true, cx);
            }
        }
    }

    fn vim_repeat(&mut self, same_way: bool, cx: &mut Context<Self>) {
        let (Some((text, forward)), Some(view)) = (self.vim.last.clone(), &self.view) else {
            return;
        };
        let missing = view.update(cx, |view, cx| {
            let query = FindQuery::plain(text.as_str())
                .regex(true)
                .case_sensitive(true);
            view.find_from_cursor(query, forward == same_way, cx);
            view.find_query_invalid() || view.find_status().total == 0
        });
        self.vim.refusal = missing.then(|| t!("editor:vim.notFound", pattern = text));
        cx.notify();
    }

    fn vim_run(&mut self, text: &str, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.view.clone() else {
            return;
        };
        match Line::read(text) {
            Line::Save => self.session.update(cx, |session, cx| session.save(cx)),
            Line::GoTo(line) => view.update(cx, |view, cx| {
                let projection = view.projection();
                let last = projection.lines().len().saturating_sub(1);
                if let Some(line) = projection.line(line.min(last)) {
                    let caret = Selection::cursor(line.from());
                    let spec = TransactionSpec::new().selection(caret).scroll_into_view();
                    view.dispatch([spec], cx);
                }
            }),
            Line::ClearSearch => {
                view.update(cx, |view, cx| view.set_find_query(FindQuery::default(), cx));
            }
            Line::Substitute(wanted) => {
                let outcome = view.update(cx, |view, cx| {
                    let query = FindQuery::plain(wanted.pattern.as_str())
                        .regex(true)
                        .case_sensitive(!wanted.ignore_case);
                    let lines = match wanted.whole_note {
                        true => ReplaceLines::All,
                        false => ReplaceLines::Caret,
                    };
                    view.replace_in_lines(&query, &wanted.replacement, lines, wanted.every, cx)
                });
                if outcome.is_none() {
                    self.vim.refusal =
                        Some(t!("editor:vim.invalidPattern", pattern = wanted.pattern));
                }
                self.report_refusal(window, cx);
            }
            Line::Unknown => {
                self.vim.refusal = Some(t!("editor:vim.unknownCommand", command = text))
            }
        }
        cx.notify();
    }

    pub(super) fn vim_keys<T: InteractiveElement>(&self, element: T, cx: &mut Context<Self>) -> T {
        element
            .on_action(cx.listener(|note, _: &VimPrompt, window, cx| {
                note.vim_ask(Prompt::Command, window, cx);
            }))
            .on_action(cx.listener(|note, _: &VimSearch, window, cx| {
                note.vim_ask(Prompt::Search, window, cx);
            }))
            .on_action(cx.listener(|note, _: &VimSearchBack, window, cx| {
                note.vim_ask(Prompt::SearchBack, window, cx);
            }))
            .on_action(cx.listener(|note, _: &VimRepeat, _, cx| note.vim_repeat(true, cx)))
            .on_action(cx.listener(|note, _: &VimRepeatBack, _, cx| note.vim_repeat(false, cx)))
    }

    pub(super) fn vim_bar(&self, window: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        if !self.mode.is_raw() || !self.settings.vim {
            return None;
        }
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let metrics = self.metrics(&theme, window);
        let row = div()
            .flex()
            .items_center()
            .gap(px(12.))
            .w_full()
            .when_some(metrics.column, |row, column| {
                row.max_w(column + metrics.gutter * 2.)
            })
            .pt(px(7.))
            .pb(px(8.))
            .px(metrics.gutter)
            .font_family(theme.fonts.mono.clone())
            .text_size(theme.scale.text.xs2)
            .font_weight(FontWeight::MEDIUM)
            .line_height(relative(1.3))
            .text_color(colors.text_tertiary);
        let row = match (&self.vim.asking, &self.vim.refusal) {
            (Some(asking), _) => row
                .capture_key_down(cx.listener(|note, event: &KeyDownEvent, window, cx| {
                    if event.keystroke.key == "escape" {
                        cx.stop_propagation();
                        note.vim_dismiss(window, cx);
                    }
                }))
                .child(asking.prompt.sign())
                .child(
                    div()
                        .flex_1()
                        .flex()
                        .items_center()
                        .h(FIELD_HEIGHT)
                        .my((theme.scale.text.xs2 * 1.3 - FIELD_HEIGHT) / 2.)
                        .text_color(colors.text_primary)
                        .child(bare_input(&asking.input).text_size(theme.scale.text.xs2)),
                ),
            (None, Some(refusal)) => row.child(
                div()
                    .text_color(colors.status_danger_fg)
                    .child(refusal.clone()),
            ),
            (None, None) => row.child(format!("--{}--", self.vim.mode.label())),
        };
        Some(
            div()
                .flex()
                .flex_none()
                .justify_center()
                .w_full()
                .border_t_1()
                .border_color(colors.border_light)
                .bg(colors.bg_primary)
                .child(row)
                .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::Line;

    #[test]
    fn command_lines_are_read() {
        assert_eq!(Line::read(" w "), Line::Save);
        assert_eq!(Line::read("12"), Line::GoTo(11));
        assert_eq!(Line::read("0"), Line::GoTo(0));
        assert_eq!(Line::read("noh"), Line::ClearSearch);
        assert_eq!(Line::read("quit"), Line::Unknown);
        assert!(matches!(Line::read("%s/a/b/g"), Line::Substitute(_)));
    }
}

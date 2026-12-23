mod bar;
mod views;

use gpui::{AppContext as _, Context, InteractiveElement, KeyDownEvent, Window};
use gpui_component::input::{InputEvent, InputState};
use markraft_gpui::{EditorEvent, FindQuery};

use super::NoteEditor;
use crate::{
    commands::{Command, RunCommand},
    editor::vim::{Effect, Key, Message, Prompt, VIM, VimKey},
    t,
};
use bar::Asking;
pub(super) use bar::VimBar;

impl NoteEditor {
    fn uses_vim(&self) -> bool {
        self.mode.is_raw() && self.settings.vim
    }

    pub(super) fn vim_event(&mut self, event: &EditorEvent) {
        if let EditorEvent::Extension { id, .. } = event
            && *id == VIM
        {
            self.vim.refusal = None;
            self.vim.listing = None;
            self.paint_vim();
        }
    }

    fn paint_vim(&self) {
        if let Some(raw) = &self.raw {
            raw.paint_vim(self.vim.state.painted());
        }
    }

    pub(super) fn vim_keys<T: InteractiveElement>(&self, element: T, cx: &mut Context<Self>) -> T {
        if !self.uses_vim() {
            return element;
        }
        element
            .on_action(cx.listener(|note, key: &VimKey, window, cx| {
                note.vim_press(key.0, window, cx);
            }))
            .capture_key_down(cx.listener(|note, event: &KeyDownEvent, window, cx| {
                let listens = note.vim.asking.is_none() && note.text_is_focused(window, cx);
                if listens
                    && let Some(key) = Key::pressed(&event.keystroke)
                    && (!note.vim.state.takes_typing() || note.vim_completes(key, cx))
                {
                    cx.stop_propagation();
                    note.vim_press(key, window, cx);
                }
            }))
    }

    fn vim_completes(&self, key: Key, cx: &mut Context<Self>) -> bool {
        let state = self.vim.state.clone();
        self.view.as_ref().is_some_and(|view| {
            view.update(cx, |view, cx| {
                view.as_extension(VIM, |ecx| state.completes(key, ecx), cx)
            })
        })
    }

    fn vim_press(&mut self, key: Key, window: &mut Window, cx: &mut Context<Self>) {
        let Some(view) = self.view.clone() else {
            return;
        };
        self.vim.refusal = None;
        self.vim.listing = None;
        let state = self.vim.state.clone();
        let effects = view.update(cx, |view, cx| {
            view.as_extension(VIM, |ecx| state.press(key, ecx), cx)
        });
        self.vim_effects(effects, window, cx);
    }

    fn vim_effects(&mut self, effects: Vec<Effect>, window: &mut Window, cx: &mut Context<Self>) {
        for effect in effects {
            match effect {
                Effect::Undo(_) | Effect::Redo(_) => {}
                Effect::View(view, count) => self.vim_view(view, count, cx),
                Effect::Ask(prompt, lead) => self.vim_ask(prompt, lead, window, cx),
                Effect::Highlight(found) => self.vim_highlight(found, cx),
                Effect::Save => self.session.update(cx, |session, cx| session.save(cx)),
                Effect::Close => {
                    window.dispatch_action(Box::new(RunCommand(Command::CloseActiveTab)), cx);
                }
                Effect::Say(message) => self.vim_say(message),
            }
        }
        self.paint_vim();
        cx.notify();
    }

    fn vim_say(&mut self, message: Message) {
        let refusal = match message {
            Message::NotFound(pattern) => t!("editor:vim.notFound", pattern = pattern),
            Message::Invalid(pattern) => t!("editor:vim.invalidPattern", pattern = pattern),
            Message::Unknown(command) => t!("editor:vim.unknownCommand", command = command),
            Message::InvalidMapping(mapping) => t!("editor:vim.invalidMapping", mapping = mapping),
            Message::NoMapping(mapping) => t!("editor:vim.noMapping", mapping = mapping),
            Message::UnknownOption(option) => t!("editor:vim.unknownOption", option = option),
            Message::InvalidOption(option) => t!("editor:vim.invalidOption", option = option),
            Message::Replaced(count, pattern) => {
                let found = t!("editor:vim.found", number = count, pattern = pattern);
                self.vim.listing = Some(found);
                return;
            }
            Message::Listing(listing) => {
                self.vim.listing = Some(listing.into());
                return;
            }
        };
        self.vim.refusal = Some(refusal);
    }

    fn vim_highlight(&self, found: Option<(String, bool)>, cx: &mut Context<Self>) {
        let query = match found {
            Some((pattern, any_case)) => FindQuery::plain(pattern.as_str())
                .regex(true)
                .case_sensitive(!any_case),
            None => FindQuery::default(),
        };
        if let Some(view) = &self.view {
            let state = self.vim.state.clone();
            view.update(cx, |view, cx| {
                state.unheard(|| view.set_find_query(query, cx));
                view.as_extension(VIM, |ecx| state.select_again(ecx), cx);
            });
        }
    }

    fn vim_ask(
        &mut self,
        prompt: Prompt,
        lead: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let input = cx.new(|cx| InputState::new(window, cx).default_value(lead));
        let events = cx.subscribe_in(&input, window, |note, _, event, window, cx| match event {
            InputEvent::PressEnter { .. } => note.vim_answer(window, cx),
            InputEvent::Blur => note.vim_dismiss(window, cx),
            _ => {}
        });
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            let end = input.value().chars().count();
            input.set_cursor_position(
                gpui_component::input::Position::new(0, u32::try_from(end).unwrap_or(0)),
                window,
                cx,
            );
        });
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
            self.vim.state.forget_keys();
            self.focus_text(window, cx);
            cx.notify();
        }
    }

    fn vim_answer(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(asking), Some(view)) = (self.vim.asking.take(), self.view.clone()) else {
            return;
        };
        let text = asking.input.read(cx).value().to_string();
        self.focus_text(window, cx);
        let state = self.vim.state.clone();
        let effects = view.update(cx, |view, cx| {
            view.as_extension(VIM, |ecx| state.answer(asking.prompt, &text, ecx), cx)
        });
        self.vim_effects(effects, window, cx);
    }
}

use gpui::{ClipboardItem, Context, SharedString, Window};
use markraft_gpui::{ContextAction, ContextRequest, ContextTarget, SelectAll};

use super::{NoteEditor, spelling::Misspelling};
use crate::{
    editor::EditorMode,
    t,
    ui::{Menu, MenuItem, show_context_menu},
};

const GUESSES: usize = 6;

impl NoteEditor {
    fn menu_item(
        cx: &Context<Self>,
        label: impl Into<SharedString>,
        choose: impl Fn(&mut Self, &mut Window, &mut Context<Self>) + 'static,
    ) -> MenuItem {
        let note = cx.weak_entity();
        MenuItem::new(label, move |window, cx| {
            note.update(cx, |note, cx| choose(note, window, cx)).ok();
        })
    }

    fn clipboard_item(
        cx: &Context<Self>,
        label: SharedString,
        action: ContextAction,
        enabled: bool,
    ) -> MenuItem {
        Self::menu_item(cx, label, move |note, window, cx| {
            if let Some(view) = &note.view {
                view.update(cx, |view, cx| view.execute_context_action(action, cx));
            }
            note.report_refusal(window, cx);
        })
        .disabled(!enabled)
    }

    fn spelling_items(
        cx: &Context<Self>,
        (misspelling, guesses): (Misspelling, Vec<String>),
    ) -> Menu {
        let mut menu = Menu::new();
        if guesses.is_empty() {
            menu = menu.label(t!("editor:menu.noGuesses"));
        }
        for guess in guesses.into_iter().take(GUESSES) {
            let misspelling = misspelling.clone();
            menu = menu.item(Self::menu_item(
                cx,
                guess.clone(),
                move |note, window, cx| {
                    note.correct(&misspelling, &guess, window, cx);
                },
            ));
        }
        let (ignored, learned) = (misspelling.written(), misspelling.written());
        menu.separator()
            .item(Self::menu_item(
                cx,
                t!("editor:menu.ignoreSpelling"),
                move |note, _, cx| note.accept_word(&ignored, false, cx),
            ))
            .item(Self::menu_item(
                cx,
                t!("editor:menu.learnSpelling"),
                move |note, _, cx| note.accept_word(&learned, true, cx),
            ))
            .separator()
    }

    pub(super) fn correct(
        &mut self,
        misspelling: &Misspelling,
        guess: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = &self.view {
            view.update(cx, |view, cx| {
                let line = view.context_source_range_snapshot(misspelling.line.text_range());
                let word = misspelling.word.clone();
                let word = line.and_then(|line| view.context_text_range(&line, word));
                let current = word.as_ref().and_then(|word| view.context_text(word));
                if let (Some(word), Some(current)) = (word, current)
                    && current.text == misspelling.written()
                {
                    view.replace_context_text(&word, guess, cx);
                }
            });
        }
        self.report_refusal(window, cx);
    }

    pub(super) fn show_menu(
        &mut self,
        request: &ContextRequest,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(view) = self.view.clone() else {
            return;
        };
        let can = view.read(cx).edit_capabilities(cx);
        let writes = self.mode != EditorMode::Preview && !self.options.read_only;
        if !writes && !can.copy {
            return;
        }
        let position = view.read(cx).position_at(request.position);
        let mut menu = match self.misspelling_at(position, cx) {
            Some(found) => Self::spelling_items(cx, found),
            None => Menu::new(),
        };
        if let ContextTarget::Link { url, .. } = &request.target {
            let (opened, copied) = (url.clone(), url.clone());
            menu = menu
                .item(Self::menu_item(
                    cx,
                    t!("editor:menu.openLink"),
                    move |note, window, cx| note.open_link(opened.clone(), window, cx),
                ))
                .item(Self::menu_item(
                    cx,
                    t!("editor:menu.copyLink"),
                    move |_, _, cx| {
                        cx.write_to_clipboard(ClipboardItem::new_string(copied.clone()));
                    },
                ))
                .separator();
        }
        if writes {
            menu = menu.item(Self::clipboard_item(
                cx,
                t!("editor:menu.cut"),
                ContextAction::Cut,
                can.cut,
            ));
        }
        menu = menu.item(Self::clipboard_item(
            cx,
            t!("editor:menu.copy"),
            ContextAction::Copy,
            can.copy,
        ));
        if writes {
            menu = menu
                .item(Self::clipboard_item(
                    cx,
                    t!("editor:menu.paste"),
                    ContextAction::Paste,
                    can.paste,
                ))
                .item(Self::clipboard_item(
                    cx,
                    t!("editor:menu.pastePlain"),
                    ContextAction::PastePlain,
                    can.paste_plain,
                ));
        }
        let select_all = Self::menu_item(cx, t!("editor:menu.selectAll"), |note, window, cx| {
            note.focus_text(window, cx);
            window.dispatch_action(Box::new(SelectAll), cx);
        });
        show_context_menu(
            menu.separator().item(select_all),
            request.position,
            window,
            cx,
        );
    }
}

use std::path::Path;

use glyph_core::{
    Core,
    api::{space_relativize_path, space_write_text},
};
use gpui::{ClipboardItem, Context, SharedString};
use gpui_component::input::InputContent;

use super::AssistantView;
use crate::ai::assistant::Question;

const ANSWER_FILE: &str = "AI Response.md";

impl AssistantView {
    fn question(&self, draft: InputContent, text: String, cx: &Context<Self>) -> Question {
        Question {
            asker: cx.entity_id(),
            draft,
            text,
            attached: self.composer.read(cx).attached().clone(),
            selection: self
                .selection
                .as_ref()
                .map(|held| held.picked.passage.clone()),
        }
    }

    pub(super) fn ask(&mut self, draft: InputContent, text: String, cx: &mut Context<Self>) {
        self.action_error = None;
        self.send(draft, text, cx);
    }

    fn send(&mut self, draft: InputContent, text: String, cx: &mut Context<Self>) {
        let question = self.question(draft, text, cx);
        self.thread.show_end();
        self.assistant
            .update(cx, |assistant, cx| assistant.ask(question, cx));
    }

    pub(super) fn retry(&mut self, reply: usize, cx: &mut Context<Self>) {
        self.action_error = None;
        let prompt = self
            .assistant
            .update(cx, |assistant, _| assistant.take_prompt(reply));
        match prompt {
            Ok(prompt) => self.send(InputContent::new(prompt.clone()), prompt, cx),
            Err(error) => self.action_error = Some(error),
        }
        cx.notify();
    }

    pub(super) fn copy(&mut self, text: &str, cx: &mut Context<Self>) {
        self.action_error = None;
        cx.write_to_clipboard(ClipboardItem::new_string(text.to_owned()));
        cx.notify();
    }

    pub(super) fn save(&mut self, text: String, cx: &mut Context<Self>) {
        self.action_error = None;
        let chosen = cx.prompt_for_new_path(&self.context.absolute(""), Some(ANSWER_FILE));
        let access = self.context.access();
        cx.spawn(async move |view, cx| {
            let saved = match chosen.await {
                Ok(Ok(Some(path))) => {
                    let work = move |core: &Core, window: &str| save_at(core, window, &path, text);
                    cx.update(|cx| access.run(cx, work)).await
                }
                Ok(Ok(None)) => return,
                Ok(Err(error)) => Err(error.to_string()),
                Err(error) => Err(error.to_string()),
            };
            let shown = view.update(cx, |view, cx| {
                view.action_error = saved.err().map(SharedString::from);
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the assistant closed before its answer was saved");
            }
        })
        .detach();
        cx.notify();
    }
}

fn save_at(core: &Core, window: &str, picked: &Path, text: String) -> Result<(), String> {
    let picked = picked.to_string_lossy().into_owned();
    let mut path = space_relativize_path(core, window, picked)?;
    if !path.to_lowercase().ends_with(".md") {
        path.push_str(".md");
    }
    space_write_text(core, window, path, text, None).map(|_| ())
}

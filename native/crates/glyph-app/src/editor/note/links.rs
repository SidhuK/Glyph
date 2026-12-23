use gpui::{App, AppContext as _, Context, Window, div, prelude::*, px};
use gpui_component::{
    WindowExt as _,
    input::{InputEvent, InputState},
};
use std::rc::Rc;

use super::NoteEditor;
use crate::{
    assets::IconName,
    t,
    ui::{Button, ButtonVariant, DialogSpec, TextField},
};

const LINK_DIALOG_WIDTH: f32 = 420.;
pub const EXAMPLE_ADDRESS: &str = "https://example.com";
const KNOWN_STARTS: [&str; 6] = ["http://", "https://", "mailto:", "tel:", "#", "/"];

pub fn full_address(written: &str) -> String {
    let written = written.trim();
    if written.is_empty() || KNOWN_STARTS.iter().any(|start| written.starts_with(start)) {
        return written.to_owned();
    }
    format!("https://{written}")
}

impl NoteEditor {
    pub fn active_link(&self, cx: &App) -> Option<String> {
        self.view.as_ref()?.read(cx).active_link()
    }

    pub fn set_link(&mut self, written: &str, window: &mut Window, cx: &mut Context<Self>) {
        let address = full_address(written);
        let address = (!address.is_empty()).then_some(address);
        self.edit_view(cx, |view, cx| view.set_link(address.as_deref(), cx));
        self.report_refusal(window, cx);
        self.focus_text(window, cx);
    }

    pub(super) fn ask_for_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let current = self.active_link(cx);
        let linked = current.is_some();
        let input = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(EXAMPLE_ADDRESS)
                .default_value(current.unwrap_or_default())
        });
        let note = cx.weak_entity();
        let written = input.downgrade();
        let submit = Rc::new(move |window: &mut Window, cx: &mut App| {
            let Some(input) = written.upgrade() else {
                return;
            };
            let address = input.read(cx).value();
            window.close_dialog(cx);
            note.update(cx, |note, cx| note.set_link(&address, window, cx))
                .ok();
        });
        let note = cx.weak_entity();
        let entered = submit.clone();
        let events = window.subscribe(&input, cx, move |_, event, window, cx| {
            if let InputEvent::PressEnter { .. } = event {
                entered(window, cx);
            }
        });
        let events = Rc::new(events);
        let field = input.clone();
        DialogSpec::new(t!("editor:ribbon.link"))
            .description(t!("editor:linkDialog.description"))
            .width(px(LINK_DIALOG_WIDTH))
            .body(move |_, _| {
                let _subscribed = events.clone();
                TextField::new(&field)
            })
            .footer(move |_, _| {
                let (submit, note) = (submit.clone(), note.clone());
                div()
                    .flex()
                    .gap(px(8.))
                    .when(linked, |row| {
                        row.child(
                            Button::new("remove-link", t!("editor:ribbon.linkRemove"))
                                .variant(ButtonVariant::Quiet)
                                .icon(IconName::Cancel01Icon)
                                .on_click(move |_, window, cx| {
                                    window.close_dialog(cx);
                                    note.update(cx, |note, cx| note.set_link("", window, cx))
                                        .ok();
                                }),
                        )
                    })
                    .child(
                        Button::new("apply-link", t!("editor:ribbon.linkApply"))
                            .variant(ButtonVariant::Primary)
                            .on_click(move |_, window, cx| submit(window, cx)),
                    )
            })
            .open(window, cx);
        input.update(cx, |input, cx| {
            input.focus(window, cx);
            input.select_all(window, cx);
        });
    }
}

#[cfg(test)]
mod tests {
    use super::full_address;

    #[test]
    fn a_bare_host_becomes_a_web_address() {
        assert_eq!(full_address(" example.com/a "), "https://example.com/a");
        assert_eq!(full_address("mailto:a@b.c"), "mailto:a@b.c");
        assert_eq!(full_address("#part"), "#part");
        assert_eq!(full_address("  "), "");
    }
}

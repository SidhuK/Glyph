use std::time::Duration;

use gpui::{
    AnyElement, App, Context, Entity, IntoElement, Render, SharedString, Subscription, Task,
    Window, div, prelude::*, px,
};

use super::{ActiveSettings, EditorMode, NoteEditor, NoteEvent, note_at};
use crate::{
    assets::IconName,
    shell::{ShellContext, register_header_item},
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{Icon, IconButton, Selectable as _},
};

const HEADER_ORDER: i32 = 0;
const LEAVE_DELAY: Duration = Duration::from_millis(120);
const BUBBLE_WIDTH: f32 = 28. * 3. + 2. * 2. + 3. * 2. + 2.;
const SHOWN: [EditorMode; 3] = [EditorMode::Raw, EditorMode::Edit, EditorMode::Preview];

fn icon(mode: EditorMode) -> IconName {
    match mode {
        EditorMode::Raw => IconName::CodeIcon,
        EditorMode::Edit => IconName::PencilEdit02Icon,
        EditorMode::Preview => IconName::EyeIcon,
    }
}

fn label(mode: EditorMode) -> gpui::SharedString {
    match mode {
        EditorMode::Raw => t!("editor:mode.raw"),
        EditorMode::Edit => t!("editor:mode.rich"),
        EditorMode::Preview => t!("editor:mode.preview"),
    }
}

pub struct ModeSwitch {
    note: Entity<NoteEditor>,
    open: bool,
    at_end: bool,
    leaving: Option<Task<()>>,
    _events: Subscription,
}

impl ModeSwitch {
    pub fn new(note: Entity<NoteEditor>, cx: &mut Context<Self>) -> Self {
        let events = cx.subscribe(&note, |_, _, event, cx| {
            if matches!(event, NoteEvent::ModeChanged(_)) {
                cx.notify();
            }
        });
        Self {
            note,
            open: false,
            at_end: false,
            leaving: None,
            _events: events,
        }
    }

    pub fn at_end(mut self) -> Self {
        self.at_end = true;
        self
    }

    fn hovered(&mut self, hovered: bool, cx: &mut Context<Self>) {
        if hovered {
            self.leaving = None;
            self.open = true;
            cx.notify();
            return;
        }
        self.leaving = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(LEAVE_DELAY).await;
            this.update(cx, |switch, cx| {
                switch.open = false;
                cx.notify();
            })
            .ok();
        }));
    }

    fn bubble(&self, mode: EditorMode, cx: &mut Context<Self>) -> AnyElement {
        let theme = cx.theme();
        let buttons = SHOWN.map(|item| {
            let note = self.note.clone();
            IconButton::new(("mode", item as usize), Icon::new(icon(item)))
                .selected(item == mode)
                .hint(label(item))
                .on_click(move |_, window, cx| {
                    note.update(cx, |note, cx| {
                        note.set_mode(item, window, cx);
                        note.focus_text(window, cx);
                    });
                })
        });
        let panel = div()
            .flex()
            .gap(px(2.))
            .p(px(3.))
            .border_1()
            .border_color(fade(theme.colors.border_default, 72.))
            .rounded(theme.radius.md)
            .bg(theme.colors.bg_primary)
            .shadow(theme.floating_shadow())
            .children(buttons);
        div()
            .id("mode-bubble")
            .occlude()
            .on_hover(cx.listener(|switch, hovered: &bool, _, cx| switch.hovered(*hovered, cx)))
            .pt(px(6.))
            .child(panel)
            .into_any_element()
    }
}

impl Render for ModeSwitch {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = self.note.read(cx).mode();
        div()
            .id("mode-switch")
            .relative()
            .on_hover(cx.listener(|switch, hovered: &bool, _, cx| switch.hovered(*hovered, cx)))
            .child(
                IconButton::new("current-mode", Icon::new(icon(mode)))
                    .when(self.at_end, |button| {
                        button.size(px(24.)).width(px(26.)).round()
                    })
                    .on_click(cx.listener(|switch, _, _, cx| switch.hovered(true, cx))),
            )
            .when(self.open, |switch| {
                let bubble = self.bubble(mode, cx);
                switch.child(
                    gpui::deferred(
                        div()
                            .absolute()
                            .top(px(28.))
                            .map(|frame| match self.at_end {
                                true => frame.right(px(0.)),
                                false => frame.left(px((28. - BUBBLE_WIDTH) / 2.)),
                            })
                            .child(bubble),
                    )
                    .with_priority(1),
                )
            })
    }
}

pub fn init(cx: &mut App) {
    register_header_item(
        HEADER_ORDER,
        cx,
        |context: &ShellContext, path: &SharedString, window: &mut Window, cx: &mut App| {
            if ActiveSettings::get(cx).zen {
                return None;
            }
            let note = note_at(context, path, cx)?;
            let key = ("mode-switch", note.entity_id());
            let switch = window.use_keyed_state(key, cx, |_, cx| ModeSwitch::new(note, cx));
            Some(switch.into_any_element())
        },
    );
}

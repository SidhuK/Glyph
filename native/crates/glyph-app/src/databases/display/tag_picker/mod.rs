mod panel;
mod trigger;

use std::rc::Rc;

use glyph_core::note_properties::tags::{normalize_tag_token, tag_label};
use gpui::{
    App, Context, Entity, IntoElement, Render, SharedString, Subscription, Window, prelude::*,
};

use self::trigger::Trigger;
use crate::{
    shell::ShellContext,
    t,
    tags::Tags,
    ui::{InputEvent, InputState, popover},
};

type PickHandler = Rc<dyn Fn(String, &mut Window, &mut App)>;

pub struct TagPicker {
    tags: Entity<Tags>,
    value: SharedString,
    label: SharedString,
    description: SharedString,
    placeholder: SharedString,
    query: Entity<InputState>,
    is_open: bool,
    on_pick: PickHandler,
    _changes: Subscription,
}

impl TagPicker {
    pub fn new(
        context: &ShellContext,
        value: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let query = cx
            .new(|cx| InputState::new(window, cx).placeholder(t!("collections.tagPicker.search")));
        let changes = cx.subscribe(&query, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            tags: context.tags.clone(),
            value,
            label: SharedString::default(),
            description: SharedString::default(),
            placeholder: SharedString::default(),
            query,
            is_open: false,
            on_pick: Rc::new(|_, _, _| {}),
            _changes: changes,
        }
    }

    pub fn titled(
        mut self,
        label: SharedString,
        description: SharedString,
        placeholder: SharedString,
    ) -> Self {
        self.label = label;
        self.description = description;
        self.placeholder = placeholder;
        self
    }

    pub fn on_pick(mut self, on_pick: impl Fn(String, &mut Window, &mut App) + 'static) -> Self {
        self.on_pick = Rc::new(on_pick);
        self
    }

    pub fn set_value(&mut self, value: SharedString, cx: &mut Context<Self>) {
        if self.value != value {
            self.value = value;
            cx.notify();
        }
    }

    fn pick(&mut self, tag: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.is_open = false;
        self.query
            .update(cx, |query, cx| query.set_value("", window, cx));
        cx.notify();
        let (on_pick, tag) = (self.on_pick.clone(), tag_label(tag));
        window.defer(cx, move |window, cx| on_pick(tag, window, cx));
    }
}

impl Render for TagPicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let chosen = normalize_tag_token(&self.value);
        let trigger = Trigger {
            label: match &chosen {
                Some(tag) => tag_label(tag).into(),
                None => self.placeholder.clone(),
            },
            detail: match chosen {
                Some(_) => t!("collections.tagPicker.selected"),
                None => t!("collections.tagPicker.open"),
            },
            is_open: self.is_open,
        };
        let (picker, changed, query) = (cx.entity(), cx.entity(), self.query.clone());
        popover("tag-picker")
            .open(self.is_open)
            .on_open_change(move |open, window, cx| {
                if *open {
                    let query = query.clone();
                    window.defer(cx, move |window, cx| {
                        query.update(cx, |query, cx| query.focus(window, cx));
                    });
                }
                changed.update(cx, |picker, cx| {
                    picker.is_open = *open;
                    cx.notify();
                });
            })
            .trigger(trigger)
            .content(move |_, _, cx| picker.update(cx, |picker, cx| picker.render_panel(cx)))
    }
}

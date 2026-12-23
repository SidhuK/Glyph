mod key_button;
mod pressed;

use glyph_core::{
    api::{shortcut_binding_reset, shortcut_binding_set},
    settings::shortcut_bindings::{
        ShortcutBindings, effective_shortcut_bindings, find_shortcut_conflict,
    },
    shortcuts::{
        AppCommand, CommandCategory, SHORTCUT_CATEGORIES, Shortcut, format_shortcut,
        shortcut_actions, validate_configurable_shortcut,
    },
};
use gpui::{
    Context, Entity, IntoElement, ModifiersChangedEvent, Render, SharedString, Subscription,
    Window, div, prelude::*, px, relative,
};

use self::{
    key_button::{BindingControls, KeyButton},
    pressed::{held, pressed},
};
use crate::{
    commands::Command,
    settings::{
        pane::Pane,
        parts::{Section, SettingsRow, error_notice, text_box},
    },
    t,
    ui::{InputEvent, InputState},
    windows::{refusal_text, shortcut_refusal},
};

fn text(key: &str) -> SharedString {
    t!(&format!("settings.general:shortcuts.{key}"))
}

fn search_id(category: CommandCategory) -> &'static str {
    match category {
        CommandCategory::Workspace => "shortcuts-workspace",
        CommandCategory::Navigation => "shortcuts-navigation",
        CommandCategory::Search => "shortcuts-search-category",
        CommandCategory::File => "shortcuts-file-operations",
        CommandCategory::Tabs => "shortcuts-tabs",
        CommandCategory::Ai => "shortcuts-ai",
        CommandCategory::Editor => "shortcuts-editor",
        CommandCategory::Settings => "shortcuts-customize",
    }
}

fn label(id: &str) -> SharedString {
    Command::from_id(id).map_or_else(|| id.to_owned().into(), Command::label)
}

fn description(id: &str) -> SharedString {
    Command::from_id(id)
        .map(Command::description)
        .unwrap_or_default()
}

fn help(id: &str, cx: &gpui::App) -> SharedString {
    Command::from_id(id)
        .filter(|command| shortcut_refusal(*command, cx).is_some())
        .map_or_else(|| description(id), |command| refusal_text(command, cx))
}

fn category_label(category: CommandCategory) -> SharedString {
    t!(&format!("commands:categories.{category}"))
}

fn is_shown(action: &AppCommand, binding: Option<&Shortcut>, query: &str) -> bool {
    let binding = binding.map(format_shortcut).unwrap_or_default();
    [
        label(&action.id),
        description(&action.id),
        category_label(action.category),
        binding.into(),
    ]
    .iter()
    .any(|text| text.to_lowercase().contains(query))
}

struct Recording {
    action: SharedString,
    draft: Option<Shortcut>,
    _keys: Subscription,
}

pub(super) struct ShortcutsPane {
    pane: Pane,
    search: Entity<InputState>,
    recording: Option<Recording>,
    error: Option<SharedString>,
    _typing: Subscription,
}

impl ShortcutsPane {
    pub fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search =
            cx.new(|cx| InputState::new(window, cx).placeholder(text("searchPlaceholder")));
        let typing = cx.subscribe(&search, |_, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            pane,
            search,
            recording: None,
            error: None,
            _typing: typing,
        }
    }

    fn stop_recording(&mut self, cx: &mut Context<Self>) {
        self.recording = None;
        self.pane
            .rows
            .update(cx, |rows, _| rows.is_recording = false);
        cx.notify();
    }

    fn record(&mut self, action: SharedString, window: &Window, cx: &mut Context<Self>) {
        self.error = None;
        let is_same = self
            .recording
            .as_ref()
            .is_some_and(|now| now.action == action);
        if is_same {
            return self.stop_recording(cx);
        }
        let shortcuts = cx.entity().downgrade();
        let handle = window.window_handle();
        let keys = cx.intercept_keystrokes(move |event, window, cx| {
            if window.window_handle() != handle {
                return;
            }
            let held = window.modifiers();
            let taken = shortcuts.update(cx, |shortcuts, cx| {
                shortcuts.recorded(&pressed(&event.keystroke, &held), cx)
            });
            if taken.is_ok() {
                window.prevent_default();
                cx.stop_propagation();
            }
        });
        self.recording = Some(Recording {
            action,
            draft: None,
            _keys: keys,
        });
        self.pane
            .rows
            .update(cx, |rows, _| rows.is_recording = true);
        cx.notify();
    }

    fn overrides<'a>(&self, cx: &'a gpui::App) -> &'a ShortcutBindings {
        &self.pane.settings(cx).shortcuts
    }

    fn problem(&self, action: &str, shortcut: &Shortcut, cx: &gpui::App) -> Option<SharedString> {
        if let Err(reason) = validate_configurable_shortcut(shortcut) {
            return Some(reason.into());
        }
        let taken = find_shortcut_conflict(shortcut, self.overrides(cx), Some(action))?;
        let shortcut = format_shortcut(shortcut);
        Some(t!(
            "settings.general:shortcuts.errors.conflict",
            shortcut = shortcut,
            action = label(taken)
        ))
    }

    fn recorded(&mut self, shortcut: &Shortcut, cx: &mut Context<Self>) {
        let Some(recording) = &self.recording else {
            return;
        };
        let action = recording.action.clone();
        if shortcut.key == "Escape" {
            self.error = None;
            return self.stop_recording(cx);
        }
        self.error = self.problem(&action, shortcut, cx);
        if self.error.is_none() {
            self.bind(action, Some(shortcut.clone()), cx);
            self.stop_recording(cx);
        }
        cx.notify();
    }

    fn follow_modifiers(&mut self, event: &ModifiersChangedEvent, cx: &mut Context<Self>) {
        if let Some(recording) = &mut self.recording {
            let is_held = event.modifiers.modified() || event.modifiers.shift;
            recording.draft = is_held.then(|| held(&event.modifiers));
            cx.notify();
        }
    }

    fn bind(&mut self, action: SharedString, binding: Option<Shortcut>, cx: &mut Context<Self>) {
        self.error = None;
        self.pane.save(cx, move |core, _| {
            shortcut_binding_set(core, &action, binding.as_ref()).map(drop)
        });
        cx.notify();
    }

    fn reset(&mut self, action: SharedString, cx: &mut Context<Self>) {
        if self
            .recording
            .as_ref()
            .is_some_and(|now| now.action == action)
        {
            self.stop_recording(cx);
        }
        self.error = None;
        self.pane.save(cx, move |core, _| {
            shortcut_binding_reset(core, &action).map(drop)
        });
        cx.notify();
    }

    fn action_row(
        &self,
        action: &'static AppCommand,
        binding: Option<&Shortcut>,
        cx: &Context<Self>,
    ) -> SettingsRow {
        let id = SharedString::from(action.id.as_str());
        let default = action.default_binding.as_ref().map(Shortcut::normalized);
        let recording = self.recording.as_ref().filter(|now| now.action == id);
        let key = match recording {
            Some(recording) => KeyButton::Recording(recording.draft.clone()),
            None => KeyButton::Resting(binding.cloned()),
        };
        let shortcuts = cx.entity();
        let (record, remove, reset) = (shortcuts.clone(), shortcuts.clone(), shortcuts);
        let (recorded, removed, restored) = (id.clone(), id.clone(), id.clone());
        let controls = BindingControls::new(label(&action.id), key, move |window, cx| {
            let action = recorded.clone();
            record.update(cx, |shortcuts, cx| shortcuts.record(action, window, cx));
        })
        .on_remove(binding.is_some(), move |_, cx| {
            let action = removed.clone();
            remove.update(cx, |shortcuts, cx| shortcuts.bind(action, None, cx));
        })
        .on_reset(binding != default.as_ref(), move |_, cx| {
            let action = restored.clone();
            reset.update(cx, |shortcuts, cx| shortcuts.reset(action, cx));
        });
        let name = self.pane.label(&[], label(&action.id), cx);
        SettingsRow::new(id, name)
            .help(help(&action.id, cx))
            .control(controls)
    }
}

impl Render for ShortcutsPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().trim().to_lowercase();
        let bindings = effective_shortcut_bindings(self.overrides(cx));
        let binding = |action: &AppCommand| bindings.get(&action.id).and_then(Option::as_ref);
        let sections = SHORTCUT_CATEGORIES.iter().filter_map(|category| {
            let rows: Vec<_> = shortcut_actions()
                .filter(|action| action.category == *category)
                .filter(|action| is_shown(action, binding(action), &query))
                .map(|action| self.action_row(action, binding(action), cx))
                .collect();
            let section = Section::new(category_label(*category))
                .placed(self.pane.place(&[search_id(*category)], cx));
            (!rows.is_empty()).then(|| section.rows(rows).into_any_element())
        });
        let sections: Vec<_> = sections.collect();
        let toolbar = div()
            .relative()
            .flex()
            .flex_col()
            .gap(px(12.))
            .child(
                self.pane
                    .place(&["shortcuts-search", "shortcuts-customize"], cx)
                    .marker(),
            )
            .child(text_box(&self.search, relative(1.), false, window, cx))
            .children(self.error.clone().map(|error| error_notice(error, cx)));
        let content = [toolbar.into_any_element()].into_iter().chain(sections);
        div()
            .pb(px(24.))
            .on_modifiers_changed(cx.listener(|shortcuts, event, _, cx| {
                shortcuts.follow_modifiers(event, cx);
            }))
            .child(super::frame(&self.pane, content.collect(), cx))
    }
}

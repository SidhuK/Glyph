use glyph_core::{
    api::AppSettings,
    settings::{
        SettingChoice,
        editable::{EditableSetting, SettingControl, SettingEditError, editable_setting_write},
    },
};
use gpui::{AppContext as _, Context, Entity, FocusHandle, Focusable as _, Subscription, Window};
use serde_json::{Value, json};

use super::state::{Palette, Step};
use crate::{
    i18n::AppText,
    t,
    ui::{InputEvent, InputState, report_error},
};

pub(super) struct SettingEditor {
    pub setting: &'static EditableSetting,
    pub input: Option<Entity<InputState>>,
    pub focus: FocusHandle,
    pub highlighted: usize,
    choices: Vec<SettingChoice>,
    _typed: Option<Subscription>,
}

pub(super) struct SettingOption {
    pub label: String,
    pub value: Value,
    pub is_selected: bool,
}

fn shown_value(value: &Value) -> String {
    match value {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        value => value.to_string(),
    }
}

impl SettingEditor {
    pub fn new(
        setting: &'static EditableSetting,
        settings: &AppSettings,
        window: &mut Window,
        cx: &mut Context<Palette>,
    ) -> Self {
        let value = setting.value(settings);
        let choices = setting.choices(settings);
        let highlighted = choices
            .iter()
            .position(|choice| value.as_str() == Some(choice.value.as_str()))
            .unwrap_or(0);
        let input = match setting.control {
            SettingControl::Path => Some((String::new(), t!("commandPalette.searchFolders"))),
            SettingControl::Number { .. } | SettingControl::Text => {
                Some((shown_value(&value), Default::default()))
            }
            _ => None,
        };
        let input = input.map(|(value, placeholder)| {
            cx.new(|cx| {
                InputState::new(window, cx)
                    .default_value(value)
                    .placeholder(placeholder)
            })
        });
        let typed = input.as_ref().map(|input| {
            cx.subscribe(input, |palette, _, event, cx| {
                if let (InputEvent::Change, Some(Step::Setting(editor))) =
                    (event, &mut palette.step)
                {
                    editor.highlighted = 0;
                    cx.notify();
                }
            })
        });
        let focus = cx.focus_handle();
        let focused = input
            .as_ref()
            .map_or_else(|| focus.clone(), |input| input.focus_handle(cx));
        window.focus(&focused, cx);
        Self {
            setting,
            input,
            focus,
            highlighted,
            choices,
            _typed: typed,
        }
    }

    pub fn picks_from_list(&self) -> bool {
        matches!(
            self.setting.control,
            SettingControl::Choice(_) | SettingControl::Path
        )
    }

    pub fn draft(&self, cx: &gpui::App) -> String {
        let input = self.input.as_ref();
        input
            .map(|input| input.read(cx).value().to_string())
            .unwrap_or_default()
    }

    pub fn options(
        &self,
        settings: &AppSettings,
        folders: &[String],
        cx: &gpui::App,
    ) -> Vec<SettingOption> {
        let value = self.setting.value(settings);
        let current = value.as_str().unwrap_or_default();
        match self.setting.control {
            SettingControl::Choice(_) => self
                .choices
                .iter()
                .map(|choice| SettingOption {
                    label: choice.label(&AppText),
                    value: json!(choice.value),
                    is_selected: choice.value == current,
                })
                .collect(),
            SettingControl::Path => {
                let query = self.draft(cx).trim().to_lowercase();
                let clear = SettingOption {
                    label: t!("commandPalette.clearValue").to_string(),
                    value: Value::Null,
                    is_selected: current.is_empty(),
                };
                let folders = folders.iter();
                let matching = folders.filter(|folder| folder.to_lowercase().contains(&query));
                std::iter::once(clear)
                    .chain(matching.map(|folder| SettingOption {
                        label: folder.clone(),
                        value: json!(folder),
                        is_selected: folder == current,
                    }))
                    .collect()
            }
            _ => Vec::new(),
        }
    }

    pub fn typed_value(&self, cx: &gpui::App) -> Option<Value> {
        let draft = self.draft(cx);
        if draft.trim().is_empty() {
            return None;
        }
        Some(match self.setting.control {
            SettingControl::Number { .. } => draft
                .trim()
                .parse::<i64>()
                .map_or_else(|_| json!(draft), |number| json!(number)),
            _ => json!(draft),
        })
    }
}

fn error_message(error: SettingEditError) -> String {
    match error {
        SettingEditError::InvalidValue => t!("commandPalette.invalidSettingValue").to_string(),
        SettingEditError::SpaceRequired => t!("commandPalette.spaceRequired").to_string(),
        SettingEditError::Failed(error) => error,
    }
}

impl Palette {
    pub(super) fn write_setting(&mut self, id: &'static str, value: Value, cx: &mut Context<Self>) {
        if self.sources.pending.is_some() {
            return;
        }
        let core = crate::app::core(cx).clone();
        let label = self
            .context
            .as_ref()
            .map(|context| context.window.clone())
            .unwrap_or_else(|| glyph_core::windows::MAIN_WINDOW_LABEL.into());
        self.sources.pending = Some((id, value.clone()));
        self.sources.setting_error = None;
        let written =
            cx.background_spawn(async move { editable_setting_write(&core, &label, id, &value) });
        let handle = cx.entity().downgrade();
        let window = self.window;
        cx.spawn(async move |_, cx| {
            let written = written.await;
            let shown = window.update(cx, |_, window, cx| {
                handle.update(cx, |palette, cx| match written {
                    Ok(()) => palette.load_settings(cx),
                    Err(error) => {
                        let error = error_message(error);
                        palette.sources.pending = None;
                        palette.sources.setting_error = Some(error.clone());
                        report_error(t!("commandPalette.settingUpdateFailed"), &error, window, cx);
                        palette.refresh(cx);
                    }
                })
            });
            if let Err(error) = shown.and_then(|shown| shown) {
                tracing::debug!(%error, "the palette closed before a setting was saved");
            }
        })
        .detach();
        self.refresh(cx);
    }

    pub(super) fn apply_option(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(Step::Setting(editor)) = &mut self.step else {
            return;
        };
        editor.highlighted = index;
        let options = editor.options(&self.sources.settings, &self.sources.folders, cx);
        let id = editor.setting.id;
        if let Some(option) = options.into_iter().nth(index) {
            self.write_setting(id, option.value, cx);
        }
    }

    pub(super) fn apply_typed(&mut self, cx: &mut Context<Self>) {
        let Some(Step::Setting(editor)) = &self.step else {
            return;
        };
        let id = editor.setting.id;
        if let Some(value) = editor.typed_value(cx) {
            self.write_setting(id, value, cx);
        }
    }
}

use std::{cell::RefCell, collections::HashMap, rc::Rc};

use glyph_core::{
    Core,
    api::AppSettings,
    settings::{
        Setting, SettingsScope, SettingsSearchFilter, SettingsTab, editable::editable_setting,
        setting_write,
    },
    windows::MAIN_WINDOW_LABEL,
};
use gpui::{
    App, AppContext as _, Bounds, Context, ElementId, Entity, Pixels, SharedString, Styled as _,
    Task, Window, px,
};
use serde_json::{Value, json};

use super::{
    parts::{Label, RowPlace, Section, SettingsRow, pill},
    writes::{SettingWrite, queue_write},
};
use crate::{
    app,
    i18n::AppText,
    shell::ShellContext,
    t,
    ui::{Glyph, Select, SelectOption},
};

pub(super) const SELECT_MIN_WIDTH: f32 = 160.;
pub(super) const SELECT_MAX_WIDTH: f32 = 260.;

#[derive(Default)]
pub(super) struct Rows {
    pub filter: Option<SettingsSearchFilter>,
    pub tab: SettingsTab,
    pub target: Option<SharedString>,
    pub error: Option<SharedString>,
    pub is_recording: bool,
    pub saving: usize,
    positions: Rc<RefCell<HashMap<&'static str, Bounds<Pixels>>>>,
}

impl Rows {
    pub fn position(&self, id: &str) -> Option<Bounds<Pixels>> {
        self.positions.borrow().get(id).copied()
    }

    pub fn enter(&mut self, tab: SettingsTab) {
        self.tab = tab;
        self.error = None;
        self.is_recording = false;
        self.positions.borrow_mut().clear();
    }

    pub fn fail(&mut self, error: impl Into<SharedString>, cx: &mut Context<Self>) {
        self.error = Some(error.into());
        cx.notify();
    }

    pub fn clear_error(&mut self, cx: &mut Context<Self>) {
        if self.error.take().is_some() {
            cx.notify();
        }
    }

    fn matches(&self, id: &str) -> Option<&[String]> {
        let filter = self.filter.as_ref()?;
        let matches = filter.pane_matches(self.tab);
        let is_match = matches.iter().any(|entry| entry.id == id);
        is_match.then_some(filter.tokens.as_slice())
    }
}

#[derive(Clone)]
pub(super) struct Pane {
    pub rows: Entity<Rows>,
    pub context: Option<ShellContext>,
}

impl Pane {
    pub fn settings<'a>(&self, cx: &'a App) -> &'a AppSettings {
        app::settings(cx)
    }

    pub fn window_label(&self) -> SharedString {
        let context = self.context.as_ref();
        context.map_or_else(
            || MAIN_WINDOW_LABEL.into(),
            |context| context.window.clone(),
        )
    }

    pub fn place(&self, ids: &[&'static str], cx: &App) -> RowPlace {
        let rows = self.rows.read(cx);
        let target = rows.target.as_ref();
        RowPlace {
            ids: ids.to_vec(),
            positions: rows.positions.clone(),
            is_target: target.is_some_and(|target| ids.contains(&target.as_ref())),
        }
    }

    pub fn label(&self, ids: &[&'static str], text: SharedString, cx: &App) -> Label {
        let rows = self.rows.read(cx);
        let label = Label::new(text);
        match ids.iter().find_map(|id| rows.matches(id)) {
            Some(tokens) => label.matching(tokens),
            None => label,
        }
    }

    pub fn section(&self, id: &'static str, title: SharedString, cx: &App) -> Section {
        Section::new(self.label(&[id], title, cx)).placed(self.place(&[id], cx))
    }

    pub fn row(&self, id: &'static str, label: SharedString, cx: &App) -> SettingsRow {
        self.row_for(&[id], label, cx)
    }

    pub fn row_for(&self, ids: &[&'static str], label: SharedString, cx: &App) -> SettingsRow {
        let id = ids.first().copied().unwrap_or_default();
        SettingsRow::new(id, self.label(ids, label, cx)).placed(self.place(ids, cx))
    }

    pub fn value(&self, id: &'static str, cx: &App) -> Value {
        editable_setting(id).map_or(Value::Null, |setting| setting.value(self.settings(cx)))
    }

    pub fn is_on(&self, id: &'static str, cx: &App) -> bool {
        self.value(id, cx) == json!(true)
    }

    pub fn write(&self, id: &'static str, value: Value, cx: &mut App) {
        queue_write(
            &self.rows,
            SettingWrite::editable(self.window_label(), id, value),
            cx,
        );
    }

    pub fn in_background<T: Send + 'static>(
        &self,
        cx: &App,
        work: impl FnOnce(&Core, &str) -> Result<T, String> + Send + 'static,
    ) -> Task<Result<T, String>> {
        let (core, window) = (app::core(cx).clone(), self.window_label());
        cx.background_spawn(async move { work(&core, &window) })
    }

    pub fn save(
        &self,
        cx: &mut App,
        work: impl FnOnce(&Core, &str) -> Result<(), String> + Send + 'static,
    ) {
        queue_write(&self.rows, SettingWrite::new(self.window_label(), work), cx);
    }

    pub fn save_in_space(
        &self,
        cx: &mut App,
        work: impl FnOnce(&Core, &SettingsScope) -> Result<(), String> + Send + 'static,
    ) {
        self.save(cx, move |core, window| {
            work(core, &space_scope(core, window)?)
        });
    }

    pub fn toggle(&self, id: &'static str, label: SharedString, cx: &App) -> SettingsRow {
        let pane = self.clone();
        self.row(id, label, cx)
            .toggle(self.is_on(id, cx), move |checked, _, cx| {
                pane.write(id, json!(checked), cx);
            })
    }

    pub fn app_toggle(
        &self,
        id: &'static str,
        label: SharedString,
        checked: bool,
        setting: &'static Setting<bool>,
        cx: &App,
    ) -> SettingsRow {
        let pane = self.clone();
        self.row(id, label, cx)
            .toggle(checked, move |checked, _, cx| {
                pane.save(cx, move |core, _| setting_write(core, setting, &checked));
            })
    }

    pub fn select_with_icons(
        &self,
        id: &'static str,
        icon: impl Fn(&str) -> Option<Glyph>,
        cx: &App,
    ) -> Select<String> {
        let settings = self.settings(cx);
        let setting = editable_setting(id);
        let choices = setting.map(|setting| setting.choices(settings));
        let options = choices.unwrap_or_default().into_iter().map(|choice| {
            let icon = icon(&choice.value);
            let option = SelectOption::new(choice.value.clone(), choice.label(&AppText));
            match icon {
                Some(icon) => option.icon(icon),
                None => option,
            }
        });
        let value = self.value(id, cx).as_str().unwrap_or_default().to_owned();
        let pane = self.clone();
        settings_select(id, value, options.collect(), cx, move |value, _, cx| {
            pane.write(id, json!(value), cx);
        })
    }

    pub fn choice(&self, id: &'static str, label: SharedString, cx: &App) -> SettingsRow {
        self.row(id, label, cx)
            .control(self.select_with_icons(id, |_| None, cx))
    }
}

pub(super) fn space_scope(core: &Core, window: &str) -> Result<SettingsScope, String> {
    match SettingsScope::for_window(core, window) {
        SettingsScope::Global => Err(t!("commandPalette.spaceRequired").to_string()),
        scope => Ok(scope),
    }
}

pub(super) fn settings_select<T: Clone + PartialEq + 'static>(
    id: impl Into<ElementId>,
    value: T,
    options: Vec<SelectOption<T>>,
    cx: &App,
    on_change: impl Fn(T, &mut Window, &mut App) + 'static,
) -> Select<T> {
    let pill = pill(cx);
    Select::new(id, value, options, on_change)
        .filled(pill.fill, pill.hovered)
        .min_w(px(SELECT_MIN_WIDTH))
        .max_w(px(SELECT_MAX_WIDTH))
}

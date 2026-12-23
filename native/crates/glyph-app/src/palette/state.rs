use glyph_core::{
    palette::{
        PaletteResult, PaletteTarget, parse_palette_query, split_scope_prefix,
        step_palette_selection,
    },
    settings::editable::{EditableSetting, SettingControl, editable_setting},
    templates::TemplateEntry,
};
use gpui::{
    AnyWindowHandle, App, AppContext as _, Context, Entity, Focusable as _, SharedString,
    Subscription, Task, Window,
};
use gpui_base::VirtualListScrollHandle;
use gpui_component::dialog::DialogId;

use super::{
    PaletteLaunch, catalog::Entry, preview::Preview, setting_editor::SettingEditor,
    sources::Sources,
};
use crate::{
    shell::{ShellContext, ShellSettings},
    t,
    ui::{InputEvent, InputState},
};

const SECRET_PHRASE: &str = "glyphglyph";

pub(super) enum Step {
    Setting(SettingEditor),
    Template(TemplateEntry),
}

pub struct Palette {
    pub(super) window: AnyWindowHandle,
    pub(super) context: Option<ShellContext>,
    pub(super) launch: PaletteLaunch,
    pub(super) input: Entity<InputState>,
    pub(super) prefix: String,
    pub(super) entries: Vec<Entry>,
    pub(super) sources: Sources,
    pub(super) results: Vec<PaletteResult>,
    pub(super) selected: Option<String>,
    pub(super) step: Option<Step>,
    pub(super) preview: Option<Preview>,
    pub(super) scroll: VirtualListScrollHandle,
    pub(super) scrolls_to_selected: bool,
    pub(super) dialog: Option<DialogId>,
    pub(super) search: Option<Task<()>>,
    pub(super) is_closed: bool,
    pub(super) alert: Option<SharedString>,
    _changes: [Subscription; 2],
    pub(super) keys: Option<Subscription>,
}

impl Palette {
    pub(super) fn new(
        context: Option<ShellContext>,
        launch: PaletteLaunch,
        query: &str,
        entries: Vec<Entry>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = cx.new(|cx| InputState::new(window, cx));
        let typed = cx.subscribe_in(&input, window, |palette, _, event, window, cx| {
            if matches!(event, InputEvent::Change) {
                palette.typed(window, cx);
            }
        });
        let zen = cx.observe_global_in::<ShellSettings>(window, |palette, window, cx| {
            if ShellSettings::get(cx).zen && !palette.is_quick() {
                palette.close(window, cx);
            }
        });
        let mut palette = Self {
            window: window.window_handle(),
            sources: Sources::new(context.as_ref(), cx),
            context,
            launch,
            input,
            prefix: String::new(),
            entries,
            results: Vec::new(),
            selected: None,
            step: None,
            preview: None,
            scroll: VirtualListScrollHandle::new(),
            scrolls_to_selected: false,
            dialog: None,
            search: None,
            is_closed: false,
            alert: None,
            _changes: [typed, zen],
            keys: None,
        };
        palette.listen_for_keys(cx);
        palette.load_sources(cx);
        palette.set_query(query, window, cx);
        palette.focus_input(window, cx);
        palette
    }

    pub(super) fn moves(&self) -> Option<&str> {
        match &self.launch {
            PaletteLaunch::Move(path) => Some(path),
            _ => None,
        }
    }

    pub(super) fn typed_text(&self, cx: &App) -> String {
        self.input.read(cx).value().to_string()
    }

    pub(super) fn query(&self, cx: &App) -> String {
        format!("{}{}", self.prefix, self.input.read(cx).value())
    }

    pub(super) fn is_secret(&self, cx: &App) -> bool {
        !self.is_quick() && self.query(cx).trim().eq_ignore_ascii_case(SECRET_PHRASE)
    }

    pub(super) fn set_query(&mut self, query: &str, window: &mut Window, cx: &mut Context<Self>) {
        self.read_query(query.to_owned(), window, cx);
    }

    fn typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.read_query(self.query(cx), window, cx);
    }

    fn read_query(&mut self, query: String, window: &mut Window, cx: &mut Context<Self>) {
        let (prefix, rest) = match self.launch {
            PaletteLaunch::Move(_) | PaletteLaunch::QuickSearch => ("", query.as_str()),
            _ => split_scope_prefix(&query),
        };
        self.prefix = prefix.to_owned();
        let placeholder = self.placeholder(&query);
        self.input.update(cx, |input, cx| {
            input.set_placeholder(placeholder, window, cx);
            if input.value() != rest {
                input.set_value(rest.to_owned(), window, cx);
            }
        });
        self.selected = None;
        self.alert = None;
        self.scroll.base_handle().set_offset(Default::default());
        self.run_search(cx);
        self.refresh(cx);
    }

    fn placeholder(&self, query: &str) -> SharedString {
        if self.is_quick() {
            return t!("quickSearch.placeholder");
        }
        if self.moves().is_some() {
            return t!("commandPalette.scopePlaceholder.folders");
        }
        match super::text::scope_id(parse_palette_query(query).scope) {
            Some(scope) => t!(&format!("commandPalette.scopePlaceholder.{scope}")),
            None => t!("commandPalette.searchEverything"),
        }
    }

    pub(super) fn refresh(&mut self, cx: &mut Context<Self>) {
        self.results = self.find_results(cx);
        self.scrolls_to_selected = true;
        self.follow_preview(cx);
        cx.notify();
    }

    pub(super) fn selected_index(&self) -> usize {
        let selected = self.selected.as_deref().and_then(|id| {
            let mut results = self.results.iter();
            results.position(|result| result.id == id && result.is_enabled)
        });
        selected
            .or_else(|| step_palette_selection(&self.results, None, true))
            .unwrap_or(0)
    }

    pub(super) fn selected_result(&self) -> Option<&PaletteResult> {
        self.results.get(self.selected_index())
    }

    pub(super) fn step_selection(&mut self, is_forward: bool, cx: &mut Context<Self>) {
        let current = self.selected_result().map(|result| result.id.clone());
        let next = step_palette_selection(&self.results, current.as_deref(), is_forward);
        self.selected = next.map(|index| self.results[index].id.clone());
        self.scrolls_to_selected = true;
        self.follow_preview(cx);
        cx.notify();
    }

    pub(super) fn entry(&self, result: &PaletteResult) -> Option<&Entry> {
        match &result.target {
            PaletteTarget::Command(id) => self.entries.iter().find(|entry| entry.item.id == *id),
            _ => None,
        }
    }

    pub fn focus_input(&self, window: &mut Window, cx: &mut App) {
        let focus = self.input.focus_handle(cx);
        window.focus(&focus, cx);
    }

    pub(super) fn leave_step(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.step = None;
        self.focus_input(window, cx);
        self.refresh(cx);
    }
}

pub(super) fn setting_of(result: &PaletteResult) -> Option<&'static EditableSetting> {
    match result.target {
        PaletteTarget::Setting(id) => editable_setting(id),
        _ => None,
    }
}

pub(super) fn is_choice(result: &PaletteResult) -> bool {
    setting_of(result).is_some_and(|setting| matches!(setting.control, SettingControl::Choice(_)))
}

pub(super) fn is_toggle(result: &PaletteResult) -> bool {
    setting_of(result).is_some_and(|setting| matches!(setting.control, SettingControl::Toggle))
}

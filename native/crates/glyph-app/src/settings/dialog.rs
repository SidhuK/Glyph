use glyph_core::settings::{SettingsSearchEntry, SettingsTab, settings_search_entries};
use gpui::{
    AnyView, App, AppContext as _, Context, Entity, FocusHandle, Focusable, ScrollHandle,
    SharedString, Subscription, Task, Window,
};
use gpui_component::{WindowExt as _, dialog::DialogId};

use super::{
    pane::{Pane, Rows},
    panes, remember_tab,
};
use crate::{
    app,
    i18n::AppText,
    shell::shell_in,
    t,
    ui::{InputEvent, InputState},
};

struct Shown {
    tab: SettingsTab,
    space: Option<SharedString>,
    view: AnyView,
}

pub struct SettingsDialog {
    pub(super) tab: SettingsTab,
    pub(super) rows: Entity<Rows>,
    pub(super) search: Entity<InputState>,
    pub(super) entries: Vec<SettingsSearchEntry>,
    pub(super) scroll: ScrollHandle,
    pub(super) nav_scroll: ScrollHandle,
    pub(super) reveal: Option<SharedString>,
    pub(super) highlight: Option<Task<()>>,
    shown: Option<Shown>,
    focus: FocusHandle,
    dialog: Option<DialogId>,
    is_open: bool,
    _typed: Subscription,
    _keys: Subscription,
}

impl Focusable for SettingsDialog {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl SettingsDialog {
    pub(super) fn new(tab: SettingsTab, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = t!("settings.general:nav.searchPlaceholder");
        let search = cx.new(|cx| InputState::new(window, cx).placeholder(placeholder));
        let typed = cx.subscribe(&search, |dialog, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                dialog.typed(cx);
            }
        });
        Self {
            tab,
            rows: cx.new(|_| Rows::default()),
            search,
            entries: settings_search_entries(&AppText),
            scroll: ScrollHandle::new(),
            nav_scroll: ScrollHandle::new(),
            reveal: None,
            highlight: None,
            shown: None,
            focus: cx.focus_handle(),
            dialog: None,
            is_open: true,
            _typed: typed,
            _keys: Self::listen_for_keys(window, cx),
        }
    }

    pub fn is_open(&self) -> bool {
        self.is_open
    }

    pub(super) fn opened(&mut self, dialog: DialogId, cx: &mut Context<Self>) {
        self.dialog = Some(dialog);
        cx.notify();
    }

    pub(super) fn closed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_open = false;
        self.shown = None;
        remember_tab(self.tab, window, cx);
    }

    pub(super) fn close(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.closed(window, cx);
        if let Some(dialog) = self.dialog.take() {
            window.close_dialog_by_id(dialog, cx);
        }
    }

    pub(super) fn is_visible(tab: SettingsTab, cx: &App) -> bool {
        tab != SettingsTab::Developer || app::settings(cx).ui.developer_mode
    }

    pub(super) fn active_tab(&self, cx: &App) -> SettingsTab {
        if Self::is_visible(self.tab, cx) {
            self.tab
        } else {
            SettingsTab::About
        }
    }

    pub fn show(&mut self, tab: SettingsTab, cx: &mut Context<Self>) {
        self.tab = tab;
        cx.notify();
    }

    pub(super) fn pane_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> AnyView {
        let tab = self.active_tab(cx);
        let context = shell_in(window, cx).and_then(|shell| shell.read(cx).context().cloned());
        let space = context.as_ref().map(|context| context.space.clone());
        let shown = self.shown.as_ref();
        if let Some(shown) = shown.filter(|shown| shown.tab == tab && shown.space == space) {
            return shown.view.clone();
        }
        self.scroll.set_offset(Default::default());
        self.rows.update(cx, |rows, _| rows.enter(tab));
        let pane = Pane {
            rows: self.rows.clone(),
            context,
        };
        let view = panes::open(tab, pane, window, cx);
        self.shown = Some(Shown {
            tab,
            space,
            view: view.clone(),
        });
        view
    }
}

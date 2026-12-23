use std::{collections::HashMap, rc::Rc};

use gpui::{AnyElement, AnyView, App, Entity, Global, Render, SharedString, Window};

use super::{Location, Section, ShellContext};
use crate::{assets::IconName, commands::Command, sidebar::SidebarView, ui::Menu};

type ViewBuilder = Rc<dyn Fn(&ShellContext, &mut Window, &mut App) -> AnyView>;
type HeaderBuilder = Rc<dyn Fn(&AnyView, &App) -> Option<AnyView>>;
type FileBuilder = Rc<dyn Fn(&ShellContext, SharedString, &mut Window, &mut App) -> AnyView>;
type Badge = Rc<dyn Fn(&ShellContext, &App) -> Option<SharedString>>;
type HeaderItem =
    Rc<dyn Fn(&ShellContext, &SharedString, &mut Window, &mut App) -> Option<AnyElement>>;
pub(crate) type SidebarMenu = Rc<dyn Fn(&ShellContext, &mut Window, &mut App) -> Menu>;
pub(crate) type NoteWindow = Rc<dyn Fn(&ShellContext, &str, &mut Window, &mut App)>;
type Shown = Rc<dyn Fn(Option<&Location>, &App) -> bool>;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PanelId {
    Assistant,
    NoteInfo,
    Details,
}

#[derive(Clone)]
pub struct Panel {
    pub id: PanelId,
    pub icon: IconName,
    pub label: fn() -> SharedString,
    pub command: Option<Command>,
    pub shown_at: fn(Option<&Location>, &App) -> bool,
    pub button_at: fn(Option<&Location>) -> bool,
}

#[derive(Clone)]
struct FileKind {
    opens: fn(&str) -> bool,
    build: FileBuilder,
}

#[derive(Clone)]
pub(super) struct List {
    pub shown: Shown,
    pub build: ViewBuilder,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotePreview {
    pub path: SharedString,
    pub text: SharedString,
    pub highlight: SharedString,
}

pub(crate) type OpenCalendar = Rc<dyn Fn(&ShellContext, &mut Window, &mut App)>;
pub(crate) type AskAi = Rc<dyn Fn(&ShellContext, &str, &mut Window, &mut App)>;
type NotePreviewBuilder = Rc<dyn Fn(&ShellContext, &NotePreview, &mut Window, &mut App) -> AnyView>;

#[derive(Default)]
struct AreaRegistry {
    sections: HashMap<Section, ViewBuilder>,
    section_headers: HashMap<Section, HeaderBuilder>,
    files: Vec<FileKind>,
    sidebar: HashMap<SidebarView, ViewBuilder>,
    sidebar_menus: HashMap<SidebarView, SidebarMenu>,
    badges: HashMap<Section, Badge>,
    list: Option<List>,
    panels: Vec<(Panel, ViewBuilder)>,
    header: Vec<(i32, HeaderItem)>,
    note_window: Option<NoteWindow>,
    sidebar_calendar: Option<ViewBuilder>,
    calendar_palette: Option<OpenCalendar>,
    note_preview: Option<NotePreviewBuilder>,
    side_peek: Option<FileBuilder>,
    ask_ai: Option<AskAi>,
}

impl Global for AreaRegistry {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(AreaRegistry::default());
}

fn boxed<V: Render>(
    build: impl Fn(&ShellContext, &mut Window, &mut App) -> Entity<V> + 'static,
) -> ViewBuilder {
    Rc::new(move |context, window, cx| build(context, window, cx).into())
}

pub fn register_section<V: Render>(
    section: Section,
    cx: &mut App,
    build: impl Fn(&ShellContext, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let sections = &mut cx.global_mut::<AreaRegistry>().sections;
    let previous = sections.insert(section, boxed(build));
    assert!(previous.is_none(), "{section:?} has two views");
}

pub fn register_section_header<V: Render>(
    section: Section,
    cx: &mut App,
    header: impl Fn(&Entity<V>, &App) -> AnyView + 'static,
) {
    let build: HeaderBuilder = Rc::new(move |view, cx| {
        let view = view.clone().downcast::<V>().ok()?;
        Some(header(&view, cx))
    });
    let headers = &mut cx.global_mut::<AreaRegistry>().section_headers;
    headers.insert(section, build);
}

pub(super) fn section_header(section: Section, view: &AnyView, cx: &App) -> Option<AnyView> {
    let build = cx.global::<AreaRegistry>().section_headers.get(&section)?;
    build(view, cx)
}

pub fn register_file_view<V: Render>(
    opens: fn(&str) -> bool,
    cx: &mut App,
    build: impl Fn(&ShellContext, SharedString, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let build: FileBuilder =
        Rc::new(move |context, path, window, cx| build(context, path, window, cx).into());
    let files = &mut cx.global_mut::<AreaRegistry>().files;
    files.push(FileKind { opens, build });
}

pub fn register_sidebar_view<V: Render>(
    view: SidebarView,
    cx: &mut App,
    build: impl Fn(&ShellContext, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let sidebar = &mut cx.global_mut::<AreaRegistry>().sidebar;
    let previous = sidebar.insert(view, boxed(build));
    assert!(previous.is_none(), "{view:?} has two views");
}

pub fn register_sidebar_menu(
    view: SidebarView,
    cx: &mut App,
    menu: impl Fn(&ShellContext, &mut Window, &mut App) -> Menu + 'static,
) {
    let menus = &mut cx.global_mut::<AreaRegistry>().sidebar_menus;
    menus.insert(view, Rc::new(menu));
}

pub(crate) fn sidebar_menu(view: SidebarView, cx: &App) -> Option<SidebarMenu> {
    cx.global::<AreaRegistry>()
        .sidebar_menus
        .get(&view)
        .cloned()
}

pub fn register_badge(
    section: Section,
    cx: &mut App,
    badge: impl Fn(&ShellContext, &App) -> Option<SharedString> + 'static,
) {
    let badges = &mut cx.global_mut::<AreaRegistry>().badges;
    badges.insert(section, Rc::new(badge));
}

pub fn register_list<V: Render>(
    cx: &mut App,
    shown: impl Fn(Option<&Location>, &App) -> bool + 'static,
    build: impl Fn(&ShellContext, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let list = List {
        shown: Rc::new(shown),
        build: boxed(build),
    };
    let previous = cx.global_mut::<AreaRegistry>().list.replace(list);
    assert!(previous.is_none(), "the list column has two views");
}

pub fn register_panel<V: Render>(
    panel: Panel,
    cx: &mut App,
    build: impl Fn(&ShellContext, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let panels = &mut cx.global_mut::<AreaRegistry>().panels;
    panels.push((panel, boxed(build)));
}

pub fn register_header_item(
    order: i32,
    cx: &mut App,
    build: impl Fn(&ShellContext, &SharedString, &mut Window, &mut App) -> Option<AnyElement> + 'static,
) {
    let header = &mut cx.global_mut::<AreaRegistry>().header;
    header.push((order, Rc::new(build)));
    header.sort_by_key(|(order, _)| *order);
}

pub fn register_sidebar_calendar<V: Render>(
    cx: &mut App,
    build: impl Fn(&ShellContext, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let calendar = &mut cx.global_mut::<AreaRegistry>().sidebar_calendar;
    let previous = calendar.replace(boxed(build));
    assert!(previous.is_none(), "the sidebar calendar has two views");
}

pub(crate) fn sidebar_calendar(
    context: &ShellContext,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let build = cx.global::<AreaRegistry>().sidebar_calendar.clone()?;
    Some(build(context, window, cx))
}

pub fn register_calendar_palette(
    cx: &mut App,
    open: impl Fn(&ShellContext, &mut Window, &mut App) + 'static,
) {
    let slot = &mut cx.global_mut::<AreaRegistry>().calendar_palette;
    let previous = slot.replace(Rc::new(open));
    assert!(previous.is_none(), "the calendar palette has two views");
}

pub(crate) fn calendar_palette(cx: &App) -> Option<OpenCalendar> {
    cx.global::<AreaRegistry>().calendar_palette.clone()
}

pub fn register_ask_ai(
    cx: &mut App,
    ask: impl Fn(&ShellContext, &str, &mut Window, &mut App) + 'static,
) {
    let previous = cx.global_mut::<AreaRegistry>().ask_ai.replace(Rc::new(ask));
    assert!(
        previous.is_none(),
        "questions for the assistant have two handlers"
    );
}

pub(crate) fn ask_ai(cx: &App) -> Option<AskAi> {
    cx.global::<AreaRegistry>().ask_ai.clone()
}

pub fn register_note_preview<V: Render>(
    cx: &mut App,
    build: impl Fn(&ShellContext, &NotePreview, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let slot = &mut cx.global_mut::<AreaRegistry>().note_preview;
    let previous = slot.replace(Rc::new(move |context, note, window, cx| {
        build(context, note, window, cx).into()
    }));
    assert!(previous.is_none(), "note previews have two views");
}

pub(crate) fn note_preview(
    context: &ShellContext,
    note: &NotePreview,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let build = cx.global::<AreaRegistry>().note_preview.clone()?;
    Some(build(context, note, window, cx))
}

pub fn register_side_peek<V: Render>(
    cx: &mut App,
    build: impl Fn(&ShellContext, SharedString, &mut Window, &mut App) -> Entity<V> + 'static,
) {
    let slot = &mut cx.global_mut::<AreaRegistry>().side_peek;
    let previous = slot.replace(Rc::new(move |context, path, window, cx| {
        build(context, path, window, cx).into()
    }));
    assert!(previous.is_none(), "the side peek has two views");
}

pub(super) fn side_peek(
    context: &ShellContext,
    path: SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let build = cx.global::<AreaRegistry>().side_peek.clone()?;
    Some(build(context, path, window, cx))
}

pub fn has_section(section: Section, cx: &App) -> bool {
    cx.global::<AreaRegistry>().sections.contains_key(&section)
}

pub fn has_list(cx: &App) -> bool {
    cx.global::<AreaRegistry>().list.is_some()
}

pub fn has_panel(panel: PanelId, cx: &App) -> bool {
    let panels = &cx.global::<AreaRegistry>().panels;
    panels.iter().any(|(known, _)| known.id == panel)
}

pub fn register_note_window(
    cx: &mut App,
    open: impl Fn(&ShellContext, &str, &mut Window, &mut App) + 'static,
) {
    cx.global_mut::<AreaRegistry>().note_window = Some(Rc::new(open));
}

pub(crate) fn note_window_opener(cx: &App) -> Option<NoteWindow> {
    cx.global::<AreaRegistry>().note_window.clone()
}

pub(super) fn location_view(
    location: &Location,
    context: &ShellContext,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let registry = cx.global::<AreaRegistry>();
    match location {
        Location::Section(section) => {
            let build = registry.sections.get(section)?.clone();
            Some(build(context, window, cx))
        }
        Location::File(path) => {
            let kind = registry.files.iter().find(|kind| (kind.opens)(path))?;
            let build = kind.build.clone();
            Some(build(context, path.clone(), window, cx))
        }
    }
}

pub(crate) fn sidebar_view(
    view: SidebarView,
    context: &ShellContext,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let build = cx.global::<AreaRegistry>().sidebar.get(&view)?.clone();
    Some(build(context, window, cx))
}

pub(crate) fn badge(section: Section, context: &ShellContext, cx: &App) -> Option<SharedString> {
    let badge = cx.global::<AreaRegistry>().badges.get(&section)?;
    badge(context, cx)
}

pub(super) fn list(cx: &App) -> Option<List> {
    cx.global::<AreaRegistry>().list.clone()
}

pub(super) fn shows_list(context: &ShellContext, cx: &App) -> bool {
    let location = context.navigation.read(cx).current();
    list(cx).is_some_and(|list| (list.shown)(location.as_ref(), cx))
}

pub(super) fn panels(location: Option<&Location>, cx: &App) -> Vec<Panel> {
    let panels = cx.global::<AreaRegistry>().panels.iter();
    panels
        .map(|(panel, _)| panel.clone())
        .filter(|panel| (panel.shown_at)(location, cx))
        .collect()
}

pub(super) fn panel_view(
    id: PanelId,
    context: &ShellContext,
    window: &mut Window,
    cx: &mut App,
) -> Option<AnyView> {
    let mut panels = cx.global::<AreaRegistry>().panels.iter();
    let build = panels.find(|(panel, _)| panel.id == id)?.1.clone();
    Some(build(context, window, cx))
}

pub(super) fn header_items(
    context: &ShellContext,
    path: &SharedString,
    window: &mut Window,
    cx: &mut App,
) -> Vec<AnyElement> {
    let items: Vec<_> = cx
        .global::<AreaRegistry>()
        .header
        .iter()
        .map(|(_, item)| item.clone())
        .collect();
    items
        .into_iter()
        .filter_map(|item| item(context, path, window, cx))
        .collect()
}

use gpui::{Action, App, Global, Pixels, Point, Window};
use gpui_component::native_menu::NativeMenu;

use super::item::{Menu, MenuEntry, SelectHandler};

#[derive(Clone, Debug, PartialEq, Action)]
#[action(namespace = glyph, no_json)]
pub struct SelectNativeMenuItem(usize);

#[derive(Default)]
struct NativeMenuHandlers(Vec<SelectHandler>);

impl Global for NativeMenuHandlers {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(NativeMenuHandlers::default());
    cx.on_action(|action: &SelectNativeMenuItem, cx| {
        let handler = cx.global::<NativeMenuHandlers>().0.get(action.0).cloned();
        let (Some(handler), Some(window)) = (handler, cx.active_window()) else {
            tracing::error!("a native menu item has no handler or window");
            return;
        };
        cx.defer(move |cx| {
            if let Err(error) = window.update(cx, |_, window, cx| handler(window, cx)) {
                tracing::warn!(%error, "the window closed before the menu item ran");
            }
        });
    });
}

fn convert(menu: Menu, handlers: &mut Vec<SelectHandler>) -> NativeMenu {
    menu.entries
        .into_iter()
        .fold(NativeMenu::new(), |native, entry| {
            let item = match entry {
                MenuEntry::Separator => return native.separator(),
                MenuEntry::Label(label) => {
                    let action = SelectNativeMenuItem(usize::MAX);
                    return native.menu_with_disabled(label, true, Box::new(action));
                }
                MenuEntry::Item(item) => item,
            };
            if let Some(submenu) = item.submenu {
                return native.submenu(item.label, convert(submenu, handlers));
            }
            let action = Box::new(SelectNativeMenuItem(handlers.len()));
            handlers.extend(item.on_select);
            if item.checked {
                native.menu_with_check(item.label, true, action)
            } else {
                native.menu_with_disabled(item.label, item.disabled, action)
            }
        })
}

pub(super) fn show(menu: Menu, position: Point<Pixels>, window: &mut Window, cx: &mut App) {
    let mut handlers = Vec::new();
    let native = convert(menu, &mut handlers);
    cx.set_global(NativeMenuHandlers(handlers));
    native.show(position, window, cx);
}

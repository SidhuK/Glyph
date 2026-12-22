use std::time::Duration;

use gpui::{Context, ScrollHandle};

use super::super::NoteEditor;

const SWITCH_DELAY: Duration = Duration::from_millis(200);

pub struct Submenu {
    pub(super) of: usize,
    pub(super) selected: Option<usize>,
    pub(super) scroll: ScrollHandle,
}

impl Submenu {
    fn new(of: usize, focused: bool) -> Self {
        Self {
            of,
            selected: focused.then_some(0),
            scroll: ScrollHandle::new(),
        }
    }

    pub(super) fn step(&mut self, count: usize, forward: bool) {
        if let Some(selected) = self.selected.filter(|_| count > 0) {
            let next = (selected + if forward { 1 } else { count - 1 }) % count;
            self.selected = Some(next);
            self.scroll.scroll_to_item(next);
        }
    }
}

impl NoteEditor {
    pub(super) fn open_submenu(&mut self, index: usize, focused: bool) -> bool {
        let Some(menu) = &mut self.menu else {
            return false;
        };
        if !menu.choices.get(index).is_some_and(|c| c.opens_group()) {
            return false;
        }
        menu.switching = None;
        menu.selected = index;
        match &mut menu.submenu {
            Some(submenu) if submenu.of == index => {
                if focused && submenu.selected.is_none() {
                    submenu.selected = Some(0);
                }
            }
            submenu => *submenu = Some(Submenu::new(index, focused)),
        }
        true
    }

    pub(super) fn hover_choice(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(menu) = &mut self.menu else {
            return;
        };
        if menu.hovered == Some(index) {
            return;
        }
        menu.hovered = Some(index);
        menu.switching = None;
        menu.selected = index;
        cx.notify();
        let Some(submenu) = &mut menu.submenu else {
            self.open_submenu(index, false);
            return;
        };
        submenu.selected = None;
        if submenu.of == index {
            return;
        }
        menu.switching = Some(cx.spawn(async move |note, cx| {
            cx.background_executor().timer(SWITCH_DELAY).await;
            note.update(cx, |note, cx| {
                if let Some(menu) = &mut note.menu {
                    menu.submenu = None;
                }
                note.open_submenu(index, false);
                cx.notify();
            })
            .ok();
        }));
    }

    pub(super) fn hover_child(&mut self, index: usize, cx: &mut Context<Self>) {
        if let Some(menu) = &mut self.menu
            && let Some(submenu) = &mut menu.submenu
            && submenu.selected != Some(index)
        {
            menu.switching = None;
            menu.hovered = None;
            menu.selected = submenu.of;
            submenu.selected = Some(index);
            cx.notify();
        }
    }
}

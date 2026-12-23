use gpui::{App, Context, EventEmitter, Pixels, Window, px};

use super::{ShellSettings, registry::PanelId};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PaneSize {
    pub initial: Pixels,
    pub min: Pixels,
    pub max: Pixels,
}

impl PaneSize {
    pub fn clamp(self, width: Pixels) -> Pixels {
        width.clamp(self.min, self.max)
    }
}

pub const SIDEBAR: PaneSize = PaneSize {
    initial: px(260.),
    min: px(220.),
    max: px(600.),
};
pub const LIST: PaneSize = PaneSize {
    initial: px(320.),
    min: px(260.),
    max: px(420.),
};
pub const PANEL: PaneSize = PaneSize {
    initial: px(340.),
    min: px(260.),
    max: px(620.),
};
const COLLAPSE_BELOW: Pixels = px(760.);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutSettings {
    pub sidebar_width: Pixels,
    pub list_width: Pixels,
    pub panel_width: Pixels,
}

impl Default for LayoutSettings {
    fn default() -> Self {
        Self {
            sidebar_width: SIDEBAR.initial,
            list_width: LIST.initial,
            panel_width: PANEL.initial,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LayoutEvent {
    Changed,
}

pub struct ShellLayout {
    sizes: LayoutSettings,
    sidebar_collapsed: bool,
    panel: Option<PanelId>,
}

impl EventEmitter<LayoutEvent> for ShellLayout {}

impl ShellLayout {
    pub fn new(sizes: LayoutSettings) -> Self {
        Self {
            sizes: LayoutSettings {
                sidebar_width: SIDEBAR.clamp(sizes.sidebar_width),
                list_width: LIST.clamp(sizes.list_width),
                panel_width: PANEL.clamp(sizes.panel_width),
            },
            sidebar_collapsed: true,
            panel: None,
        }
    }

    pub fn sizes(&self) -> LayoutSettings {
        self.sizes
    }

    pub fn panel(&self) -> Option<PanelId> {
        self.panel
    }

    pub fn sidebar_hidden(&self, window: &Window, cx: &App) -> bool {
        ShellSettings::get(cx).zen
            || self.sidebar_collapsed
            || window.viewport_size().width <= COLLAPSE_BELOW
    }

    fn change(&mut self, change: impl FnOnce(&mut LayoutSettings), cx: &mut Context<Self>) {
        let before = self.sizes;
        change(&mut self.sizes);
        if self.sizes != before {
            cx.emit(LayoutEvent::Changed);
            cx.notify();
        }
    }

    pub fn set_sidebar_collapsed(&mut self, collapsed: bool, cx: &mut Context<Self>) {
        if self.sidebar_collapsed != collapsed {
            self.sidebar_collapsed = collapsed;
            cx.notify();
        }
    }

    pub fn toggle_sidebar(&mut self, window: &Window, cx: &mut Context<Self>) {
        if window.viewport_size().width > COLLAPSE_BELOW {
            self.set_sidebar_collapsed(!self.sidebar_collapsed, cx);
        }
    }

    pub fn follow_window(&mut self, window: &Window, cx: &mut Context<Self>) {
        if window.viewport_size().width <= COLLAPSE_BELOW {
            self.set_sidebar_collapsed(true, cx);
        }
    }

    pub fn resize_sidebar(&mut self, width: Pixels, cx: &mut Context<Self>) {
        self.change(|sizes| sizes.sidebar_width = SIDEBAR.clamp(width), cx);
    }

    pub fn resize_list(&mut self, width: Pixels, cx: &mut Context<Self>) {
        self.change(|sizes| sizes.list_width = LIST.clamp(width), cx);
    }

    pub fn resize_panel(&mut self, width: Pixels, cx: &mut Context<Self>) {
        self.change(|sizes| sizes.panel_width = PANEL.clamp(width), cx);
    }

    pub fn open_panel(&mut self, panel: Option<PanelId>, cx: &mut Context<Self>) {
        if self.panel != panel {
            self.panel = panel;
            cx.notify();
        }
    }

    pub fn close_panel(&mut self, panel: PanelId, cx: &mut Context<Self>) {
        if self.panel == Some(panel) {
            self.open_panel(None, cx);
        }
    }

    pub fn toggle_panel(&mut self, panel: PanelId, cx: &mut Context<Self>) {
        let next = (self.panel != Some(panel)).then_some(panel);
        self.open_panel(next, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn stored_sizes_are_brought_into_range() {
        let layout = ShellLayout::new(LayoutSettings {
            sidebar_width: px(12.),
            list_width: px(9000.),
            ..LayoutSettings::default()
        });
        assert_eq!(layout.sizes().sidebar_width, SIDEBAR.min);
        assert_eq!(layout.sizes().list_width, LIST.max);
    }
}

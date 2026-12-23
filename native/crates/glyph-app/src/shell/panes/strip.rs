mod reveal;

use std::{cell::Cell, rc::Rc, time::Duration};

use glyph_core::workspace::{TabId, WorkspaceTab};
use gpui::{
    AnyElement, Bounds, Context, DragMoveEvent, FontWeight, IntoElement, Pixels, Point, Role,
    ScrollHandle, SharedString, Task, Window, canvas, div, prelude::*, px,
};

use super::{PaneArea, PaneSnapshot, drops::DraggedTab, tab::Tab, tab_width};
use crate::{
    commands::{Command, shortcut_for},
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{FocusRing as _, Hinted as _, WindowDrag as _},
};

pub(super) const TAB_GAP: f32 = 5.;
pub(super) const TAB_HEIGHT: f32 = 28.;
pub(super) const LEAVE: Duration = Duration::from_millis(270);

#[derive(Clone)]
pub(super) struct Leaving {
    pub tab: WorkspaceTab,
    index: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Reorder {
    pub moved: TabId,
    pub over: TabId,
}

#[derive(Default)]
pub(super) struct Strip {
    tabs: Vec<WorkspaceTab>,
    entering: Option<TabId>,
    leaving: Vec<Leaving>,
    pub drag: Option<Reorder>,
    scroll: ScrollHandle,
    bounds: Rc<Cell<Bounds<Pixels>>>,
    overflows: bool,
    crowded_at: Option<Pixels>,
    room: Pixels,
    active: Option<TabId>,
    is_revealed: bool,
    _left: Option<Task<()>>,
}

pub(super) struct Shown {
    pub tab: WorkspaceTab,
    pub leaving: bool,
}

impl Strip {
    pub fn contains(&self, position: Point<Pixels>) -> bool {
        self.bounds.get().contains(&position)
    }

    fn follow(&mut self, tabs: Vec<WorkspaceTab>) -> bool {
        let known = |tabs: &[WorkspaceTab], id| tabs.iter().any(|tab| tab.id == id);
        let added: Vec<TabId> = tabs
            .iter()
            .map(|tab| tab.id)
            .filter(|id| !known(&self.tabs, *id))
            .collect();
        self.entering = match added.as_slice() {
            [id] if !self.tabs.is_empty() => Some(*id),
            _ => None,
        };
        let gone: Vec<Leaving> = self
            .tabs
            .iter()
            .enumerate()
            .filter(|(_, tab)| !known(&tabs, tab.id))
            .map(|(index, tab)| Leaving {
                tab: tab.clone(),
                index,
            })
            .collect();
        self.tabs = tabs;
        self.leaving = gone;
        !self.leaving.is_empty()
    }

    fn shown(&self) -> Vec<Shown> {
        let mut tabs: Vec<WorkspaceTab> = self.tabs.clone();
        if let Some(Reorder { moved, over }) = self.drag {
            let place = |id| tabs.iter().position(|tab| tab.id == id);
            if let (Some(from), Some(to)) = (place(moved), place(over)) {
                let tab = tabs.remove(from);
                tabs.insert(to, tab);
            }
        }
        let mut shown: Vec<Shown> = tabs
            .into_iter()
            .map(|tab| Shown {
                tab,
                leaving: false,
            })
            .collect();
        for gone in &self.leaving {
            let index = gone.index.min(shown.len());
            shown.insert(
                index,
                Shown {
                    tab: gone.tab.clone(),
                    leaving: true,
                },
            );
        }
        shown
    }

    fn tab_at(&self, position: Point<Pixels>, width: Pixels) -> Option<TabId> {
        let bounds = self.scroll.bounds();
        let x = position.x - bounds.left() - self.scroll.offset().x;
        let index = (x / (width + px(TAB_GAP))).max(0.) as usize;
        let last = self.tabs.len().checked_sub(1)?;
        Some(self.tabs[index.min(last)].id)
    }
}

impl PaneArea {
    pub(super) fn follow_strips(&mut self, cx: &mut Context<Self>) {
        let navigation = self.context.navigation.read(cx);
        let panes: Vec<(String, Vec<WorkspaceTab>)> = navigation
            .tabs()
            .panes()
            .into_iter()
            .map(|pane| (pane.id.to_owned(), pane.tabs.into_iter().cloned().collect()))
            .collect();
        self.strips
            .retain(|pane, _| panes.iter().any(|(id, _)| id == pane));
        for (pane, tabs) in panes {
            let strip = self.strips.entry(pane.clone()).or_default();
            if !strip.follow(tabs) {
                continue;
            }
            strip._left = Some(cx.spawn(async move |area, cx| {
                cx.background_executor().timer(LEAVE).await;
                let ended = area.update(cx, |area, cx| {
                    if let Some(strip) = area.strips.get_mut(&pane) {
                        strip.leaving.clear();
                    }
                    cx.notify();
                });
                if let Err(error) = ended {
                    tracing::debug!(%error, "the space closed while a tab was closing");
                }
            }));
        }
    }

    pub(super) fn render_strip(
        &mut self,
        pane: &PaneSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let has_strip = pane.tabs.len() > 1 || pane.tabs.first().is_some_and(|tab| tab.is_pinned);
        if !has_strip {
            return None;
        }
        let strip = self.strips.entry(pane.id.clone()).or_default();
        strip.show_active(pane.active);
        let (scroll, bounds) = (strip.scroll.clone(), strip.bounds.clone());
        let (entering, drag, overflows) = (strip.entering, strip.drag, strip.overflows);
        let shown = strip.shown();
        let width = tab_width(window);
        let context = &self.context;
        let tabs: Vec<Tab> = shown
            .into_iter()
            .map(|shown| Tab {
                is_active: Some(shown.tab.id) == pane.active,
                is_entering: Some(shown.tab.id) == entering,
                is_dragged: drag.is_some_and(|drag| drag.moved == shown.tab.id),
                is_leaving: shown.leaving,
                tab: shown.tab,
                width,
                context: context.clone(),
            })
            .collect();
        let (area, id) = (cx.weak_entity(), pane.id.clone());
        let (measured, area_bounds) = (scroll.clone(), bounds.clone());
        let watch = canvas(
            move |_, window, cx| {
                let (excess, room) = (measured.max_offset().x, area_bounds.get().size.width);
                window.defer(cx, move |_, cx| {
                    let changed = area.update(cx, |area, cx| {
                        let strip = area.strips.get_mut(&id);
                        if strip.is_some_and(|strip| strip.measured(excess, room, width)) {
                            cx.notify();
                        }
                    });
                    if let Err(error) = changed {
                        tracing::debug!(%error, "the tabs closed while they were measured");
                    }
                });
            },
            |_, _, _, _| {},
        );
        let row = div()
            .id("tabs")
            .flex()
            .min_w_0()
            .items_center()
            .gap(px(TAB_GAP))
            .overflow_x_scroll()
            .track_scroll(&scroll)
            .children(tabs);
        let add = self.render_add(&pane.id, cx).into_any_element();
        let has_more = overflows && pane.tabs.len() > 1;
        let menu = has_more.then(|| self.render_tab_menu(pane, cx).into_any_element());
        let theme = cx.theme();
        let (over, dropped) = (pane.id.clone(), pane.id.clone());
        Some(
            div()
                .id("tab-strip")
                .keeps_window_still()
                .relative()
                .flex()
                .min_w_0()
                .items_center()
                .gap(px(TAB_GAP))
                .px(px(6.))
                .py(px(2.))
                .rounded_full()
                .border_1()
                .border_color(fade(theme.colors.border_light, 24.))
                .bg(fade(theme.colors.bg_tertiary, 66.))
                .overflow_hidden()
                .on_drag_move(cx.listener(
                    move |area, event: &DragMoveEvent<DraggedTab>, window, cx| {
                        let tab = event.drag(cx).clone();
                        if tab.pane.as_ref() != over {
                            return;
                        }
                        let position = event.event.position;
                        let is_here = event.bounds.contains(&position);
                        let width = tab_width(window);
                        let Some(strip) = area.strips.get_mut(&over) else {
                            return;
                        };
                        let target = is_here.then(|| strip.tab_at(position, width)).flatten();
                        let drag = Some(Reorder {
                            moved: tab.id,
                            over: target.unwrap_or(tab.id),
                        });
                        if strip.drag != drag {
                            strip.drag = drag;
                            cx.notify();
                        }
                    },
                ))
                .can_drop({
                    let pane = pane.id.clone();
                    move |dragged, _, _| {
                        dragged
                            .downcast_ref::<DraggedTab>()
                            .is_some_and(|tab| tab.pane.as_ref() == pane)
                    }
                })
                .on_drop(cx.listener(move |area, _: &DraggedTab, _, cx| {
                    let strip = area.strips.get_mut(&dropped);
                    let Some(Reorder { moved, over }) = strip.and_then(|strip| strip.drag.take())
                    else {
                        return;
                    };
                    cx.notify();
                    if moved != over {
                        area.context.navigation.update(cx, |navigation, cx| {
                            navigation.change(cx, |tabs| tabs.reorder(moved, over));
                        });
                    }
                }))
                .child(row)
                .child(add)
                .children(menu)
                .child(
                    canvas(move |area, _, _| bounds.set(area), |_, _, _, _| {})
                        .absolute()
                        .inset_0(),
                )
                .child(watch.absolute().size_0())
                .into_any_element(),
        )
    }

    fn render_add(&self, pane: &str, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let label = t!("tabs.openBlankTab");
        let title: SharedString = match shortcut_for(Command::NewTab, cx) {
            Some(shortcut) => format!("{label} ({})", shortcut.label()).into(),
            None => label,
        };
        let theme = cx.theme();
        let colors = theme.colors;
        let pane = pane.to_owned();
        div()
            .id("add-tab")
            .flex()
            .flex_none()
            .size(px(TAB_HEIGHT))
            .items_center()
            .justify_center()
            .rounded(theme.radius.xl2)
            .text_size(theme.scale.text.md)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_tertiary)
            .hover(move |style| style.text_color(colors.text_primary))
            .active(|style| style.opacity(0.85))
            .role(Role::Button)
            .tab_index(0)
            .inner_focus_ring(cx)
            .child("+")
            .on_click(cx.listener(move |area, _, _, cx| {
                area.context.navigation.update(cx, |navigation, cx| {
                    navigation.change(cx, |tabs| tabs.open_blank_in_pane(&pane));
                });
            }))
            .hinted(title)
    }
}

#[cfg(test)]
mod tests {
    use glyph_core::workspace::WorkspaceTabs;

    use super::*;

    fn labels(strip: &Strip) -> Vec<(String, bool)> {
        strip
            .shown()
            .into_iter()
            .map(|shown| {
                let target = shown.tab.content.target().unwrap_or_default().to_owned();
                (target, shown.leaving)
            })
            .collect()
    }

    fn open(tabs: &mut WorkspaceTabs, path: &str) -> TabId {
        tabs.open_blank();
        tabs.open_file(path);
        tabs.active_tab_id().unwrap()
    }

    #[test]
    fn one_new_tab_grows_and_closed_tabs_stay_until_they_have_left() {
        let (mut tabs, mut strip) = (WorkspaceTabs::default(), Strip::default());
        let first = open(&mut tabs, "a.md");
        assert!(!strip.follow(tabs.tabs().to_vec()));
        assert_eq!(strip.entering, None);
        let second = open(&mut tabs, "b.md");
        strip.follow(tabs.tabs().to_vec());
        assert_eq!(strip.entering, Some(second));
        tabs.close(first);
        assert!(strip.follow(tabs.tabs().to_vec()));
        assert_eq!(
            labels(&strip),
            [("a.md".to_owned(), true), ("b.md".to_owned(), false)]
        );
        strip.leaving.clear();
        assert_eq!(labels(&strip), [("b.md".to_owned(), false)]);
    }

    #[test]
    fn a_dragged_tab_takes_the_place_under_the_pointer() {
        let (mut tabs, mut strip) = (WorkspaceTabs::default(), Strip::default());
        let ids = ["a.md", "b.md", "c.md"].map(|path| open(&mut tabs, path));
        strip.follow(tabs.tabs().to_vec());
        strip.drag = Some(Reorder {
            moved: ids[0],
            over: ids[2],
        });
        let shown: Vec<String> = labels(&strip).into_iter().map(|(path, _)| path).collect();
        assert_eq!(shown, ["b.md", "c.md", "a.md"]);
        tabs.reorder(ids[0], ids[2]);
        let kept: Vec<_> = tabs
            .tabs()
            .iter()
            .filter_map(|tab| tab.content.file_path())
            .collect();
        assert_eq!(kept, shown);
    }
}

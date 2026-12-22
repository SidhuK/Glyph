use gpui::{AnyElement, Context, SharedString, Task, Window, deferred, div, prelude::*, px};

use super::{edit::Part, panel::PropertiesPanel};
use crate::{
    editor::space::LinkChoice,
    theme::ActiveTheme as _,
    ui::{FloatingSurface, menu_row_frame},
};

const WIDTH: f32 = 280.;

pub struct LinkMenu {
    from: usize,
    to: usize,
    choices: Vec<LinkChoice>,
    selected: usize,
    _loading: Task<()>,
}

pub fn open_link(value: &str, cursor: usize) -> Option<(usize, &str)> {
    let before = value.get(..cursor)?;
    let from = before.rfind("[[")?;
    let query = &before[from + 2..];
    (!query.contains(['[', ']', '\n'])).then_some((from, query.trim()))
}

impl PropertiesPanel {
    pub(super) fn suggest_links(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(space), Some(editing)) = (self.space.clone(), &mut self.editing) else {
            return;
        };
        let state = editing.state.read(cx);
        let (value, to) = (state.value(), state.cursor());
        let Some((from, query)) = open_link(&value, to) else {
            editing.links = None;
            return;
        };
        let query = query.to_owned();
        let work = space.run(cx, move |space| space.suggest_links(&query, false));
        let loading = cx.spawn_in(window, async move |this, cx| {
            let found = work.await;
            this.update(cx, |panel, cx| {
                let menu = panel.editing.as_mut().and_then(|held| held.links.as_mut());
                match (menu, found) {
                    (Some(menu), Ok(choices)) => {
                        menu.choices = choices;
                        menu.selected = 0;
                    }
                    (_, Err(error)) => tracing::warn!("cannot suggest links: {error}"),
                    _ => {}
                }
                cx.notify();
            })
            .ok();
        });
        let held = editing.links.take().map(|menu| menu.choices);
        editing.links = Some(LinkMenu {
            from,
            to,
            choices: held.unwrap_or_default(),
            selected: 0,
            _loading: loading,
        });
    }

    fn links(&mut self) -> Option<&mut LinkMenu> {
        let menu = self.editing.as_mut()?.links.as_mut()?;
        (!menu.choices.is_empty()).then_some(menu)
    }

    pub(super) fn close_links(&mut self, cx: &mut Context<Self>) -> bool {
        let shown = self.links().is_some();
        if let Some(editing) = &mut self.editing {
            editing.links = None;
        }
        cx.notify();
        shown
    }

    pub(super) fn step_link(&mut self, down: bool, cx: &mut Context<Self>) -> bool {
        let Some(menu) = self.links() else {
            return false;
        };
        let count = menu.choices.len();
        let step = if down { 1 } else { count - 1 };
        menu.selected = (menu.selected + step) % count;
        cx.notify();
        true
    }

    pub(super) fn accept_link(
        &mut self,
        tab: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(menu) = self.links() else {
            return false;
        };
        let Some(choice) = menu.choices.get(menu.selected).cloned() else {
            return false;
        };
        let (from, to) = (menu.from, menu.to);
        let Some(editing) = &mut self.editing else {
            return false;
        };
        let closed = !tab || choice.insert.contains('#');
        let end = if closed { "]]" } else { "" };
        let written = format!("[[{}{end}", choice.insert);
        editing.links = None;
        editing.state.update(cx, |state, cx| {
            let value = state.value();
            let (before, after) = (&value[..from], &value[to..]);
            let next = format!("{before}{written}{after}");
            let caret = from + written.len();
            state.set_value(next, window, cx);
            state.set_selected_range(caret..caret, cx);
        });
        cx.notify();
        true
    }

    pub(super) fn link_menu(&self, row: usize, cx: &mut Context<Self>) -> Option<AnyElement> {
        let menu = self.editing(row, Part::Text)?.links.as_ref()?;
        if menu.choices.is_empty() {
            return None;
        }
        let theme = cx.theme().clone();
        let rows = menu.choices.iter().enumerate().map(|(index, choice)| {
            menu_row_frame(index == menu.selected, cx)
                .id(("property-link", index))
                .h_auto()
                .py(px(5.))
                .child(
                    div()
                        .min_w_0()
                        .child(div().truncate().child(SharedString::from(&choice.title)))
                        .child(
                            div()
                                .truncate()
                                .text_size(theme.scale.text.xs)
                                .text_color(theme.colors.text_tertiary)
                                .child(SharedString::from(&choice.path)),
                        ),
                )
                .on_mouse_down(
                    gpui::MouseButton::Left,
                    cx.listener(move |panel, _, window, cx| {
                        window.prevent_default();
                        cx.stop_propagation();
                        if let Some(menu) = panel.links() {
                            menu.selected = index;
                        }
                        panel.accept_link(false, window, cx);
                    }),
                )
        });
        let rows: Vec<_> = rows.collect();
        let surface = FloatingSurface::new().p(px(4.)).w(px(WIDTH)).children(rows);
        Some(
            deferred(
                div()
                    .absolute()
                    .top_full()
                    .left_0()
                    .mt(px(4.))
                    .occlude()
                    .child(surface),
            )
            .with_priority(3)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::open_link;

    #[test]
    fn a_link_is_open_until_its_brackets_close() {
        assert_eq!(open_link("see [[Pro", 9), Some((4, "Pro")));
        assert_eq!(open_link("[[A]] b", 7), None);
        assert_eq!(open_link("[[A]] [[é", 10), Some((6, "é")));
        assert_eq!(open_link("plain", 5), None);
    }
}

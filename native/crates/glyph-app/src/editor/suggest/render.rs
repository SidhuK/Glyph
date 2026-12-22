use gpui::{
    Anchor, AnyElement, Bounds, Context, IntoElement, MouseButton, MouseDownEvent, MouseMoveEvent,
    Pixels, Window, anchored, deferred, div, point, prelude::*, px,
};

use super::{
    super::NoteEditor,
    Footer, SuggestMenu,
    row::{child_row, choice_row},
};
use crate::{
    t,
    theme::ActiveTheme as _,
    ui::{FloatingSurface, KeyHint},
};

pub(super) const ROW: f32 = 28.;
const SECTION: f32 = 9.;
const PADDING: f32 = 4.;
const GAP: f32 = 6.;
const EDGE: f32 = 8.;
const SUBMENU_GAP: f32 = 4.;
const LINKS_WIDTH: f32 = 280.;
const LINKS_HEIGHT: f32 = 260.;
const SLASH_WIDTH: f32 = 240.;
const SLASH_HEIGHT: f32 = 360.;
const SUBMENU_WIDTH: f32 = 208.;
const FOOTER: f32 = 30.;
const PRIORITY: usize = 3;

struct Band {
    top: Pixels,
    bottom: Pixels,
    below: bool,
}

impl Band {
    fn around(line: Bounds<Pixels>, wanted: Pixels, window: &Window) -> Self {
        let height = window.viewport_size().height;
        let below = height - px(EDGE) - line.bottom() - px(GAP);
        let above = line.top() - px(GAP) - px(EDGE);
        if wanted <= below || below >= above {
            Self {
                top: line.bottom() + px(GAP),
                bottom: height - px(EDGE),
                below: true,
            }
        } else {
            Self {
                top: px(EDGE),
                bottom: line.top() - px(GAP),
                below: false,
            }
        }
    }

    fn height(&self) -> Pixels {
        (self.bottom - self.top).max(px(0.))
    }
}

impl SuggestMenu {
    fn width(&self) -> Pixels {
        px(if self.is_slash() {
            SLASH_WIDTH
        } else {
            LINKS_WIDTH
        })
    }

    fn row_top(&self, index: usize) -> Pixels {
        let sections = self.choices.iter().take(index + 1);
        let sections = sections.filter(|choice| choice.starts_section()).count();
        px(PADDING + ROW * index as f32 + SECTION * sections as f32)
    }

    fn height(&self) -> Pixels {
        let rows = self.row_top(self.choices.len()) + px(PADDING);
        let footer = if self.footer().is_some() { FOOTER } else { 0. };
        let limit = if self.is_slash() {
            SLASH_HEIGHT
        } else {
            LINKS_HEIGHT
        };
        (rows + px(footer)).min(px(limit))
    }
}

fn footer(kind: Footer, cx: &gpui::App) -> impl IntoElement {
    let theme = cx.theme();
    let hint = |keys: &[&'static str], label: Option<gpui::SharedString>| {
        div()
            .flex()
            .items_center()
            .gap(px(4.))
            .children(
                keys.iter()
                    .map(|key| KeyHint::new(vec![(*key).into()]).ink(theme.colors.text_secondary)),
            )
            .children(label)
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(12.))
        .mt(px(4.))
        .mx(px(-PADDING))
        .mb(px(-PADDING))
        .px(px(12.))
        .py(px(6.))
        .border_t_1()
        .border_color(theme.colors.border_light)
        .text_color(theme.colors.text_tertiary)
        .text_size(theme.scale.text.xs)
        .map(|bar| match kind {
            Footer::Links => bar.child(t!("editor:linkSuggest.footer")),
            Footer::Tags => bar
                .child(hint(&["↑", "↓"], Some(t!("editor:tagSuggest.select"))))
                .child(hint(&["↩"], Some(t!("editor:tagSuggest.insert"))))
                .child(hint(&["esc"], None).ml_auto()),
        })
}

fn keeps_focus(_: &MouseDownEvent, window: &mut Window, cx: &mut gpui::App) {
    window.prevent_default();
    cx.stop_propagation();
}

impl NoteEditor {
    pub(in crate::editor) fn suggestions(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let menu = self.menu.as_ref().filter(|menu| menu.is_shown())?;
        let line = self
            .view
            .as_ref()?
            .read(cx)
            .bounds_of(menu.from..menu.from)?;
        let band = Band::around(line, menu.height(), window);
        let height = menu.height().min(band.height());
        let right = window.viewport_size().width - px(EDGE);
        let width = menu.width();
        let left = line.left().min(right - width).max(px(EDGE));
        let top = if band.below {
            band.top
        } else {
            band.bottom - height
        };
        let rows = menu.choices.iter().enumerate().map(|(index, choice)| {
            let query = &menu.trigger.query;
            let active = menu.selected == index;
            let row = choice_row(choice, menu.trigger.kind, query, active, cx);
            div()
                .id(("choice", index))
                .relative()
                .flex_none()
                .when(choice.starts_section(), |row| {
                    row.pt(px(SECTION)).child(
                        div()
                            .absolute()
                            .top(px(SECTION / 2.))
                            .left(px(EDGE))
                            .right(px(EDGE))
                            .h(px(1.))
                            .bg(cx.theme().colors.border_light),
                    )
                })
                .child(row)
                .on_mouse_move(cx.listener(move |note, _: &MouseMoveEvent, _, cx| {
                    note.hover_choice(index, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |note, event, window, cx| {
                        keeps_focus(event, window, cx);
                        if !note.open_submenu(index, true) {
                            let by_tab = !note.mode.is_raw();
                            note.accept(index, by_tab, window, cx);
                        }
                        cx.notify();
                    }),
                )
        });
        let list = FloatingSurface::new().w(width).h(height).child(
            div()
                .id("suggestions")
                .flex()
                .flex_col()
                .size_full()
                .p(px(PADDING))
                .overflow_y_scroll()
                .track_scroll(&menu.scroll)
                .children(rows)
                .children(menu.footer().map(|kind| footer(kind, cx))),
        );
        let submenu = self.submenu(menu, &band, point(left, top), window, cx);
        let shell = div()
            .on_mouse_down_out(cx.listener(|note, event: &MouseDownEvent, _, cx| {
                if !note.is_over_submenu(event.position) {
                    note.close_menu(cx);
                }
            }))
            .child(list);
        Some(
            deferred(
                div()
                    .child(
                        anchored()
                            .anchor(Anchor::TopLeft)
                            .position(point(left, top))
                            .child(shell),
                    )
                    .children(submenu),
            )
            .with_priority(PRIORITY)
            .into_any_element(),
        )
    }

    fn is_over_submenu(&self, at: gpui::Point<Pixels>) -> bool {
        let submenu = self.menu.as_ref().and_then(|menu| menu.submenu.as_ref());
        submenu.is_some_and(|submenu| submenu.scroll.bounds().dilate(px(PADDING)).contains(&at))
    }

    fn submenu(
        &self,
        menu: &SuggestMenu,
        band: &Band,
        origin: gpui::Point<Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        let submenu = menu.submenu.as_ref()?;
        let items = menu.choices.get(submenu.of)?.children();
        let height = px(PADDING * 2. + ROW * items.len() as f32).min(band.height());
        let row = origin.y + menu.row_top(submenu.of) + menu.scroll.offset().y - px(PADDING);
        let top = row.min(band.bottom - height).max(band.top);
        let beside = origin.x + menu.width() + px(SUBMENU_GAP);
        let fits = beside + px(SUBMENU_WIDTH) + px(EDGE) <= window.viewport_size().width;
        let left = if fits {
            beside
        } else {
            (origin.x - px(SUBMENU_GAP + SUBMENU_WIDTH)).max(px(EDGE))
        };
        let rows = items.iter().enumerate().map(|(index, item)| {
            let action = item.action.clone();
            div()
                .id(("child", index))
                .flex_none()
                .child(child_row(item, submenu.selected == Some(index), cx))
                .on_mouse_move(cx.listener(move |note, _: &MouseMoveEvent, _, cx| {
                    note.hover_child(index, cx);
                }))
                .on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |note, event, window, cx| {
                        keeps_focus(event, window, cx);
                        note.run_slash(&action, window, cx);
                    }),
                )
        });
        let list = FloatingSurface::new().w(px(SUBMENU_WIDTH)).h(height).child(
            div()
                .id("suggestion-submenu")
                .flex()
                .flex_col()
                .size_full()
                .p(px(PADDING))
                .overflow_y_scroll()
                .track_scroll(&submenu.scroll)
                .children(rows),
        );
        Some(
            anchored()
                .anchor(Anchor::TopLeft)
                .position(point(left, top))
                .child(list)
                .into_any_element(),
        )
    }
}

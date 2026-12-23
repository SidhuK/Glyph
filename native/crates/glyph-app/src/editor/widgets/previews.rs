use std::{
    cell::{Cell, RefCell},
    collections::HashMap,
    rc::Rc,
};

use gpui::{
    AnyElement, App, AppContext as _, Bounds, Entity, FontWeight, MouseButton, Pixels,
    SharedString, Subscription, Window, div, point, prelude::*, px, size,
};
use markraft_gpui::{PlacedLine, Widget};

use super::{Excerpts, Frame, live::LivePreviews};
use crate::{
    editor::{
        present::{Facts, Level},
        previews::{
            Canvas, CanvasEvent, MERMAID_HEIGHT, PreviewKind, open_viewer, page_markdown, runs_code,
        },
    },
    t,
    theme::{Theme, color::fade},
    ui::{HoverFill, HoverFilled as _},
};

const KEPT: usize = 48;
const SMALLEST: Pixels = px(80.);
const FIRST: Pixels = px(240.);
const LARGEST: Pixels = px(960.);
const ABOVE: Pixels = px(8.);
const BELOW: Pixels = px(14.);
const FRAME: Pixels = px(2.);
const PAGE_PADDING: Pixels = px(12.);
const BUTTON: Pixels = px(28.);
const NOTICE: Pixels = px(28.);

type Key = (PreviewKind, SharedString, usize);

struct Shown {
    canvas: Entity<Canvas>,
    height: Pixels,
    before: Rc<Cell<usize>>,
    _events: Subscription,
}

#[derive(Clone, Default)]
pub struct Previews {
    canvases: Rc<RefCell<HashMap<Key, Shown>>>,
    live: LivePreviews,
}

fn page_height(source: &str, facts: &Facts, excerpts: &Excerpts) -> Pixels {
    let notice = if runs_code(source) { NOTICE } else { px(0.) };
    let body = page_markdown(source).map_or(SMALLEST, |text| excerpts.height(&text, facts));
    (body + notice + PAGE_PADDING * 2. + FRAME).clamp(SMALLEST, LARGEST)
}

fn picture_height(canvas: &Canvas, width: Pixels) -> Pixels {
    if canvas.failed() {
        return SMALLEST;
    }
    canvas
        .height_in(f32::from(width - FRAME))
        .map_or(FIRST, |height| {
            (px(height.ceil()) + FRAME).clamp(SMALLEST, LARGEST)
        })
}

impl Previews {
    fn height(&self, source: &str) -> Pixels {
        let held = self.canvases.borrow();
        let key = (PreviewKind::Svg, SharedString::from(source.to_owned()), 0);
        held.get(&key).map_or(FIRST, |shown| shown.height)
    }

    fn canvas(&self, key: Key, before: usize, frame: &Frame<'_>, cx: &mut App) -> Entity<Canvas> {
        let mut held = self.canvases.borrow_mut();
        if held.len() > KEPT && !held.contains_key(&key) {
            held.clear();
        }
        let theme = &frame.facts.theme;
        let shown = held.entry(key.clone()).or_insert_with(|| {
            let canvas = cx.new(|cx| Canvas::new(key.0, key.1, theme, cx));
            let place = Rc::new(Cell::new(before));
            let (note, at) = (frame.note.downgrade(), place.clone());
            let events = cx.subscribe(&canvas, move |_, event, cx| {
                if matches!(event, CanvasEvent::EditRequested) {
                    note.update(cx, |note, cx| note.show_code(at.get(), cx))
                        .ok();
                }
            });
            Shown {
                canvas,
                height: FIRST,
                before: place,
                _events: events,
            }
        });
        shown.before.set(before);
        let canvas = shown.canvas.clone();
        drop(held);
        canvas.update(cx, |canvas, cx| canvas.follow(theme, cx));
        canvas
    }

    fn measure(&self, key: &Key, width: Pixels, frame: &Frame<'_>, window: &Window, cx: &App) {
        let mut held = self.canvases.borrow_mut();
        let Some(shown) = held.get_mut(key) else {
            return;
        };
        let height = picture_height(shown.canvas.read(cx), width);
        if std::mem::replace(&mut shown.height, height) == height {
            return;
        }
        let note = frame.note.downgrade();
        window.on_next_frame(move |window, cx| {
            note.update(cx, |note, cx| note.refresh_presentation(cx))
                .ok();
            window.refresh();
        });
    }
}

fn padding(own: &Level) -> Pixels {
    own.bottom.unwrap_or_default() - own.top.unwrap_or_default()
}

fn gap_after(facts: &Facts, index: usize) -> Pixels {
    let gap = facts.flow(index).map(|flow| {
        let inside = flow.own().bottom.unwrap_or_default();
        flow.below - inside
    });
    gap.unwrap_or_default()
}

fn margin_below(facts: &Facts, index: usize) -> Pixels {
    (BELOW - gap_after(facts, index)).max(px(0.))
}

fn margin_above(facts: &Facts, index: usize) -> Pixels {
    let gap = index.checked_sub(1).map_or(px(0.), |before| {
        let shown = facts.preview(before).is_some();
        let own = shown.then(|| margin_below(facts, before));
        gap_after(facts, before) + own.unwrap_or_default()
    });
    (ABOVE - gap).max(px(0.))
}

pub fn height(
    facts: &Facts,
    index: usize,
    previews: &Previews,
    excerpts: &Excerpts,
) -> Option<Pixels> {
    let source = facts.line_text(index);
    let whole = match facts.preview(index)? {
        PreviewKind::Mermaid => MERMAID_HEIGHT,
        PreviewKind::Svg => previews.height(source),
        PreviewKind::Html => match previews.live.height(source) {
            Some(height) => (height + FRAME).clamp(SMALLEST, LARGEST),
            None => page_height(source, facts, excerpts),
        },
    };
    let flow = facts.flow(index)?;
    let margins = margin_above(facts, index) + margin_below(facts, index);
    Some((whole + margins - flow.above - padding(flow.own())).max(px(1.)))
}

fn button(
    id: (&'static str, usize),
    label: SharedString,
    theme: &Theme,
) -> gpui::Stateful<gpui::Div> {
    let colors = theme.colors;
    let hover = crate::theme::color::mix(colors.bg_primary, 82., colors.bg_active);
    div()
        .id(id)
        .h(BUTTON)
        .px(px(10.))
        .flex()
        .items_center()
        .rounded(theme.radius.md)
        .border_1()
        .border_color(fade(colors.border_light, 76.))
        .bg(fade(colors.bg_primary, 88.))
        .text_size(theme.scale.text.sm)
        .font_weight(FontWeight::MEDIUM)
        .text_color(colors.text_secondary)
        .hover_fill(HoverFill::new(hover, theme.radius.md))
        .hover(move |style| style.text_color(colors.text_primary))
        .cursor_pointer()
        .block_mouse_except_scroll()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .child(label)
}

fn buttons(frame: &Frame<'_>, before: usize, kind: PreviewKind, source: &str) -> gpui::Div {
    let theme = &frame.facts.theme;
    let (note, opener) = (frame.note.clone(), frame.note.clone());
    let source = SharedString::from(source.to_owned());
    let open = button(
        ("preview-open", before),
        t!("editor:codeBlock.focusedViewer.open"),
        theme,
    )
    .on_click(move |_, window, cx| {
        let space = opener.read(cx).space(cx);
        open_viewer(kind, source.clone(), space, window, cx);
    });
    let edit = button(("preview-edit", before), kind.edit_label(), theme).on_click(
        move |_, window, cx| {
            note.update(cx, |note, cx| {
                note.show_code(before, cx);
                note.focus_text(window, cx);
            });
        },
    );
    div()
        .absolute()
        .top(px(10.))
        .right(px(10.))
        .flex()
        .gap(px(8.))
        .child(open)
        .child(edit)
}

pub fn notice(theme: &Theme) -> gpui::Div {
    div()
        .flex_none()
        .h(NOTICE)
        .flex()
        .items_center()
        .text_size(theme.scale.text.xs)
        .text_color(theme.colors.text_tertiary)
        .child(t!("editor:codeBlock.htmlWithoutScripts"))
}

fn page(
    frame: &Frame<'_>,
    source: &str,
    excerpts: &Excerpts,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let shown = page_markdown(source).and_then(|text| excerpts.view(&text, frame, window, cx));
    let body = match shown {
        Ok(view) => {
            let full =
                page_markdown(source).map_or(SMALLEST, |text| excerpts.height(&text, frame.facts));
            div().w_full().h(full).child(view).into_any_element()
        }
        Err(error) => div()
            .text_color(frame.facts.theme.colors.status_danger_fg)
            .child(SharedString::from(error))
            .into_any_element(),
    };
    div()
        .id(("page", frame.lines.first().map_or(0, |line| line.index)))
        .size_full()
        .p(PAGE_PADDING)
        .overflow_y_scroll()
        .when(runs_code(source), |page| {
            page.child(notice(&frame.facts.theme))
        })
        .child(body)
        .into_any_element()
}

fn card(
    frame: &Frame<'_>,
    line: &PlacedLine,
    twin: usize,
    stores: (&Previews, &Excerpts),
    window: &mut Window,
    cx: &mut App,
) -> Option<Widget> {
    let facts = frame.facts;
    let kind = facts.preview(line.index)?;
    let flow = facts.flow(line.index)?;
    let own = *flow.own();
    let before = line.from.checked_sub(1)?;
    let source = facts.line_text(line.index);
    let left = frame.column.left() + own.left;
    let top = line.bounds.top() + own.top.unwrap_or_default() + margin_above(facts, line.index);
    let bottom =
        line.text.bottom() + own.bottom.unwrap_or_default() - margin_below(facts, line.index);
    let width = frame.column.right() - own.right - left;
    let theme = &facts.theme;
    let content = if kind == PreviewKind::Html {
        let live = stores.0.live.view(source, twin, frame, window, cx);
        live.unwrap_or_else(|| page(frame, source, stores.1, window, cx))
    } else {
        let key = (kind, SharedString::from(source.to_owned()), twin);
        let canvas = stores.0.canvas(key.clone(), before, frame, cx);
        if kind == PreviewKind::Svg {
            stores.0.measure(&key, width, frame, window, cx);
        }
        canvas.into_any_element()
    };
    let element = div()
        .id(("preview", before))
        .relative()
        .size_full()
        .overflow_hidden()
        .rounded(theme.radius.lg)
        .border_1()
        .border_color(fade(theme.colors.border_default, 84.))
        .bg(theme.colors.bg_inset)
        .text_color(theme.colors.text_primary)
        .font_family(theme.fonts.ui.clone())
        .block_mouse_except_scroll()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .child(content)
        .when(facts.is_editing(), |card| {
            card.child(buttons(frame, before, kind, source))
        });
    Some(Widget {
        bounds: Bounds::new(point(left, top), size(width, (bottom - top).max(px(0.)))),
        element: element.into_any_element(),
    })
}

pub fn cards(
    frame: &Frame<'_>,
    previews: &Previews,
    excerpts: &Excerpts,
    window: &mut Window,
    cx: &mut App,
) -> Vec<Widget> {
    let mut seen: HashMap<&str, usize> = HashMap::new();
    let mut widgets = Vec::new();
    for line in frame.lines {
        if frame.facts.preview(line.index).is_none() {
            continue;
        }
        let twins = seen.entry(frame.facts.line_text(line.index)).or_default();
        let twin = std::mem::replace(twins, *twins + 1);
        widgets.extend(card(frame, line, twin, (previews, excerpts), window, cx));
    }
    widgets
}

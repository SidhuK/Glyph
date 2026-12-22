use gpui::{
    AnyElement, App, Bounds, FontWeight, IntoElement as _, MouseButton, Pixels, SharedString,
    Window, div, point, prelude::*, px, size,
};
use markraft_gpui::Widget;

use super::{Excerpts, Frame};
use crate::{
    assets::IconName,
    editor::{
        present::{BlockKind, Facts, leading, link_name},
        space::Embed,
        text::passage,
    },
    t,
    theme::color::fade,
    ui::Icon,
};

const BORDER: Pixels = px(1.);
const PAD_TOP: Pixels = px(10.);
const PAD_BOTTOM: Pixels = px(12.);
const PAD_X: Pixels = px(16.);
const GAP: Pixels = px(6.);
const LINK_SCALE: f32 = 0.85;
const TALLEST: Pixels = px(512.);

enum Body {
    Status(SharedString),
    Text(String),
}

fn body(facts: &Facts, target: &str) -> Body {
    match facts.embeds.get(target) {
        None => Body::Status(t!("editor:embed.loading")),
        Some(Embed::Missing) => Body::Status(t!("editor:embed.noteMissing")),
        Some(Embed::Failed(_)) => Body::Status(t!("editor:embed.unavailable")),
        Some(Embed::Note { text, .. }) => match passage(text, target) {
            None => Body::Status(t!("editor:embed.passageMissing")),
            Some(text) if text.is_empty() => Body::Status(t!("editor:embed.empty")),
            Some(text) => Body::Text(text),
        },
    }
}

fn body_height(facts: &Facts, body: &Body, excerpts: &Excerpts) -> Pixels {
    match body {
        Body::Status(_) => leading(facts.theme.scale.text.base, 1.6),
        Body::Text(text) => excerpts.height(text, facts).min(TALLEST),
    }
}

pub fn height(facts: &Facts, index: usize, excerpts: &Excerpts) -> Option<Pixels> {
    let target = facts.embed_target(index)?;
    let body = body(facts, &target);
    let inner = facts.metrics.line_height + GAP + body_height(facts, &body, excerpts);
    Some(BORDER * 2. + PAD_TOP + inner + PAD_BOTTOM)
}

fn link(frame: &Frame<'_>, target: &str) -> AnyElement {
    let theme = &frame.facts.theme;
    let colors = theme.colors;
    let missing = matches!(frame.facts.embeds.get(target), Some(Embed::Missing));
    let ink = if missing {
        colors.text_tertiary
    } else {
        colors.interactive_accent
    };
    let note = frame.note.clone();
    let address = target.to_owned();
    let text = frame.facts.metrics.size * LINK_SCALE;
    div()
        .id("embed-link")
        .flex()
        .flex_none()
        .items_center()
        .self_start()
        .gap(px(2.))
        .max_w_full()
        .h(frame.facts.metrics.line_height)
        .text_size(text)
        .font_weight(FontWeight::MEDIUM)
        .text_color(ink)
        .cursor_pointer()
        .child(
            Icon::new(IconName::WikiLinkFileIcon)
                .size(theme.scale.icon.sm)
                .color(colors.text_tertiary),
        )
        .child(
            div()
                .truncate()
                .border_b_1()
                .border_color(fade(colors.text_tertiary, 45.))
                .line_height(leading(text, 1.3))
                .child(SharedString::from(link_name(target))),
        )
        .child(
            Icon::new(IconName::WikiLinkArrowIcon)
                .stroke(1.75)
                .size(text * 0.72)
                .color(fade(ink, 58.)),
        )
        .on_click(move |_, window, cx| {
            note.update(cx, |note, cx| {
                note.open_wiki_link(address.clone(), window, cx);
            });
        })
        .into_any_element()
}

fn card(
    frame: &Frame<'_>,
    at: usize,
    target: &str,
    excerpts: &Excerpts,
    window: &mut Window,
    cx: &mut App,
) -> AnyElement {
    let theme = &frame.facts.theme;
    let colors = theme.colors;
    let body = body(frame.facts, target);
    let height = body_height(frame.facts, &body, excerpts);
    let shown = match body {
        Body::Text(text) => match excerpts.view(&text, frame, window, cx) {
            Ok(view) => view.into_any_element(),
            Err(error) => SharedString::from(error).into_any_element(),
        },
        Body::Status(status) => div()
            .text_color(colors.text_tertiary)
            .text_size(theme.scale.text.base)
            .line_height(leading(theme.scale.text.base, 1.6))
            .child(status)
            .into_any_element(),
    };
    div()
        .id(("embed", at))
        .size_full()
        .flex()
        .flex_col()
        .gap(GAP)
        .pt(PAD_TOP)
        .pb(PAD_BOTTOM)
        .px(PAD_X)
        .border(BORDER)
        .border_color(colors.border_light)
        .rounded(theme.radius.md)
        .hover(|style| style.border_color(colors.border_default))
        .font_family(frame.facts.metrics.font.clone())
        .block_mouse_except_scroll()
        .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
        .child(link(frame, target))
        .child(div().w_full().h(height).overflow_hidden().child(shown))
        .into_any_element()
}

pub fn cards(
    frame: &Frame<'_>,
    excerpts: &Excerpts,
    window: &mut Window,
    cx: &mut App,
) -> Vec<Widget> {
    let mut widgets = Vec::new();
    for line in frame.lines {
        let Some(flow) = frame.facts.flow(line.index) else {
            continue;
        };
        let own = flow.own();
        if own.kind != BlockKind::Embed || frame.facts.touches_line(line.index) {
            continue;
        }
        let Some(target) = frame.facts.embed_target(line.index) else {
            continue;
        };
        let left = frame.column.left() + own.left;
        let width = frame.column.right() - own.right - left;
        widgets.push(Widget {
            bounds: Bounds::new(
                point(left, line.text.top()),
                size(width, line.text.size.height),
            ),
            element: card(frame, line.from, &target, excerpts, window, cx),
        });
    }
    widgets
}

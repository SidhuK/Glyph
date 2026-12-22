use glyph_core::community_invite::CommunityAction;
use gpui::{BoxShadow, Hsla, IntoElement, black, div, point, prelude::*, px, white};

use crate::theme::{color::hex, ring};

pub(super) struct PageColors {
    pub background: Hsla,
    pub text: Hsla,
    pub muted: Hsla,
    pub line: Hsla,
    pub subtle: Hsla,
    pub link: Hsla,
}

impl PageColors {
    pub fn shadows(&self) -> Vec<BoxShadow> {
        vec![
            ring(1., self.line),
            BoxShadow {
                color: black().opacity(0.45),
                offset: point(px(0.), px(12.)),
                blur_radius: px(12.),
                spread_radius: px(-14.),
                inset: false,
            },
        ]
    }
}

pub(super) fn page_colors(action: CommunityAction, is_dark: bool) -> PageColors {
    let palette = |[background, text, muted, line, subtle, link]: [Hsla; 6]| PageColors {
        background,
        text,
        muted,
        line,
        subtle,
        link,
    };
    match (action, is_dark) {
        (CommunityAction::Starred, false) => {
            palette([0xffffff, 0x1f2328, 0x59636e, 0xd1d9e0, 0xf6f8fa, 0x0969da].map(hex))
        }
        (CommunityAction::Starred, true) => {
            palette([0x0d1117, 0xf0f6fc, 0x9198a1, 0x3d444d, 0x151b23, 0x4493f8].map(hex))
        }
        (CommunityAction::Joined, false) => palette([
            hex(0xffffff),
            hex(0x060607),
            hex(0x5c5e66),
            black().opacity(0.1),
            hex(0xf2f3f5),
            hex(0x0969da),
        ]),
        (CommunityAction::Joined, true) => palette([
            hex(0x313338),
            hex(0xf2f3f5),
            hex(0xb5bac1),
            white().opacity(0.08),
            hex(0x2b2d31),
            hex(0x4493f8),
        ]),
    }
}

pub(super) fn browser_bar(address: &'static str, colors: &PageColors) -> impl IntoElement {
    let line = colors.line;
    let light = move || div().flex_none().size(px(6.)).rounded_full().bg(line);
    div()
        .flex()
        .items_center()
        .gap(px(4.))
        .h(px(20.))
        .px(px(8.))
        .rounded_t(px(9.))
        .border_b_1()
        .border_color(line)
        .bg(colors.subtle)
        .children([light(), light(), light()])
        .child(
            div().flex().flex_1().justify_center().child(
                div()
                    .px(px(14.))
                    .rounded(px(5.))
                    .bg(colors.background)
                    .text_color(colors.muted)
                    .text_size(px(9.))
                    .line_height(px(14.))
                    .child(address),
            ),
        )
}

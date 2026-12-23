use std::ops::Range;

use glyph_core::tasks::quick_add::{QuickAddDraft, QuickAddTokenKind};
use gpui::{Context, Hsla, IntoElement, canvas, div, fill, point, prelude::*, px};

use super::{TaskFields, fields::INPUT_HEIGHT};
use crate::{
    app::day,
    tasks::widgets::{due_tone, priority_tone},
    theme::{ActiveTheme as _, color::fade},
    ui::bare_input,
};

const FILL: f32 = 16.;
const RADIUS: f32 = 4.;
const PADDING: f32 = 2.;

impl TaskFields {
    fn token_tone(&self, kind: QuickAddTokenKind, cx: &Context<Self>) -> Hsla {
        let theme = cx.theme();
        match kind {
            QuickAddTokenKind::Due(date) => {
                let due = glyph_core::dates::iso_date(date);
                due_tone(&due, day(cx).read(cx).today(), theme)
            }
            QuickAddTokenKind::Priority(priority) => priority_tone(priority, theme),
            QuickAddTokenKind::Tag => theme.colors.palette_purple,
        }
    }

    pub(super) fn render_input(
        &self,
        draft: &QuickAddDraft,
        cx: &Context<Self>,
    ) -> impl IntoElement + use<> {
        let tokens: Vec<(Range<usize>, Hsla)> = draft
            .tokens
            .iter()
            .map(|token| {
                let tone = fade(self.token_tone(token.kind, cx), FILL);
                (token.range.clone(), tone)
            })
            .collect();
        let input = self.title.clone();
        let marks = canvas(
            |_, _, _| {},
            move |shown, _, window, cx| {
                let input = input.read(cx);
                for (range, tone) in tokens {
                    let Some(bounds) = input.range_to_bounds(&range) else {
                        continue;
                    };
                    let text = window.line_height().min(bounds.size.height);
                    let inset = (bounds.size.height - text) / 2. - px(PADDING) / 2.;
                    let mut mark = bounds.inset(px(0.));
                    mark.origin += point(px(-1.), inset);
                    mark.size.height -= inset * 2.;
                    mark.size.width += px(2.);
                    let mark = mark.intersect(&shown.dilate(px(1.)));
                    window.paint_quad(fill(mark, tone).corner_radii(px(RADIUS)));
                }
            },
        );
        div().size_full().child(marks.absolute().inset_0()).child(
            bare_input(&self.title)
                .h(px(INPUT_HEIGHT))
                .text_size(cx.theme().scale.text.base),
        )
    }
}

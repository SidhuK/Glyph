use gpui::{
    AnyElement, Context, FontWeight, IntoElement, SharedString, Window, div, prelude::*, px,
    relative,
};

use super::{panel::InfoPanel, parts::quiet_line};
use crate::{
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{HoverFill, HoverFilled as _},
};

const INDENTS: [f32; 4] = [0., 14., 26., 38.];

#[derive(Clone)]
enum Place {
    Block(usize),
    Anchor(String),
}

struct Entry {
    level: usize,
    title: SharedString,
    place: Place,
}

impl InfoPanel {
    fn outline_entries(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (Vec<Entry>, Option<usize>) {
        let Some(note) = &self.note else {
            return (Vec::new(), None);
        };
        if note.read(cx).mode().is_raw() {
            let entries = self.facts.headings.iter().map(|heading| Entry {
                level: heading.level.into(),
                title: heading.text.clone().into(),
                place: Place::Anchor(heading.slug.clone()),
            });
            return (entries.collect(), None);
        }
        note.update(cx, |note, cx| {
            let headings = note.headings(window, cx);
            let active = note.active_heading(&headings, window, cx);
            let entries = headings.iter().map(|heading| Entry {
                level: heading.level,
                title: heading.title.clone().into(),
                place: Place::Block(heading.before),
            });
            (entries.collect(), active)
        })
    }

    pub(super) fn outline_tab(&self, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let (entries, active) = self.outline_entries(window, cx);
        let theme = cx.theme().clone();
        let colors = theme.colors;
        let section = div().pt(px(8.)).pb(px(10.));
        if entries.is_empty() {
            return section
                .child(quiet_line(t!("editor:infoSidebar.contents.empty"), &theme))
                .into_any_element();
        }
        let surface = fade(colors.bg_tertiary, 42.);
        let rows = entries.into_iter().enumerate().map(|(index, entry)| {
            let indent = px(INDENTS[entry.level.clamp(1, 4) - 1]);
            let on = active == Some(index);
            let strong = on || entry.level == 1;
            let place = entry.place;
            div()
                .id(("outline-item", index))
                .relative()
                .flex()
                .items_center()
                .w_full()
                .min_h(theme.scale.px(33.))
                .py(px(5.))
                .pr(px(8.))
                .pl(px(8.) + indent)
                .rounded(theme.radius.md)
                .text_size(theme.scale.text.xs)
                .line_height(relative(1.3))
                .text_color(if strong {
                    colors.text_primary
                } else {
                    colors.text_secondary
                })
                .when(strong, |row| row.font_weight(FontWeight::MEDIUM))
                .when(on, |row| row.bg(surface))
                .cursor_pointer()
                .hover_fill(HoverFill::new(surface, theme.radius.md))
                .hover(move |style| style.text_color(colors.text_primary))
                .when(entry.level > 1, |row| {
                    row.child(
                        div()
                            .absolute()
                            .top_0()
                            .bottom_0()
                            .left(indent - px(2.))
                            .w(px(1.))
                            .bg(colors.border_light),
                    )
                })
                .child(div().min_w_0().truncate().child(entry.title))
                .on_click(cx.listener(move |panel, _, window, cx| {
                    panel.go_to(&place, window, cx);
                }))
        });
        let rows: Vec<_> = rows.collect();
        section
            .flex()
            .flex_col()
            .gap(px(1.))
            .children(rows)
            .into_any_element()
    }

    fn go_to(&self, place: &Place, window: &mut Window, cx: &mut Context<Self>) {
        let Some(note) = &self.note else {
            return;
        };
        note.update(cx, |note, cx| match place {
            Place::Block(before) => note.jump_to_heading(*before, window, cx),
            Place::Anchor(slug) => note.scroll_to_anchor(slug, window, cx),
        });
    }
}

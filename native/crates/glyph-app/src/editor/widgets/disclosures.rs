use gpui::{
    AnyElement, App, Bounds, ElementId, IntoElement as _, MouseButton, Pixels, SharedString,
    Window, div, point, prelude::*, px, size,
};
use markraft_gpui::Widget;

use super::{
    Frame, apply,
    details::{set_details_open, summary},
};
use crate::{
    assets::IconName,
    editor::present::{BlockKind, RAIL_GAP, item_level},
    t,
    theme::{
        Theme,
        color::fade,
        motion::{Curve, FAST},
    },
    ui::{Hinted as _, HoverFill, HoverFilled as _, Icon, animate},
};

const CHEVRON: Pixels = px(12.);
const OPEN_TURN: f32 = 0.25;

type Handler = Box<dyn Fn(&mut Window, &mut App)>;

struct Toggle {
    id: ElementId,
    open: bool,
    label: SharedString,
    side: Pixels,
    act: Handler,
}

impl Toggle {
    fn element(self, theme: &Theme, window: &mut Window, cx: &mut App) -> AnyElement {
        let colors = theme.colors;
        let target = if self.open { OPEN_TURN } else { 0. };
        let key = SharedString::from(format!("{:?}", self.id));
        let turn = animate(key, target, (FAST, Curve::Ease), window, cx);
        let act = self.act;
        div()
            .id(self.id)
            .size(self.side)
            .flex()
            .items_center()
            .justify_center()
            .rounded(theme.radius.sm)
            .text_color(fade(colors.text_tertiary, 84.))
            .hover_fill(HoverFill::new(
                fade(colors.bg_secondary, 82.),
                theme.radius.sm,
            ))
            .hover(|style| style.text_color(colors.text_secondary))
            .cursor_pointer()
            .block_mouse_except_scroll()
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .on_click(move |_, window, cx| act(window, cx))
            .child(
                Icon::new(IconName::DisclosureIcon)
                    .size(CHEVRON)
                    .stroke(1.35)
                    .turn(turn),
            )
            .hinted(self.label)
            .into_any_element()
    }
}

fn collapse_label(open: bool) -> SharedString {
    if open {
        t!("editor:headingCollapse.collapse")
    } else {
        t!("editor:headingCollapse.expand")
    }
}

fn branch_label(open: bool) -> SharedString {
    if open {
        t!("editor:listCollapse.collapseBranch")
    } else {
        t!("editor:listCollapse.expandBranch")
    }
}

pub fn toggles(frame: &Frame<'_>, window: &mut Window, cx: &mut App) -> Vec<Widget> {
    let facts = frame.facts;
    let settings = &facts.metrics.settings;
    let side = facts.metrics.toggle_rail;
    let theme = &facts.theme;
    let mut widgets = Vec::new();
    let mut summaries = Vec::new();
    let mut place = |x: Pixels, y: Pixels, toggle: Toggle, window: &mut Window, cx: &mut App| {
        widgets.push(Widget {
            bounds: Bounds::new(point(x, y), size(side, side)),
            element: toggle.element(theme, window, cx),
        });
    };
    for line in frame.lines {
        let Some(flow) = facts.flow(line.index) else {
            continue;
        };
        let own = flow.own();
        if matches!(own.kind, BlockKind::Heading(_)) && settings.collapsible_headings {
            let before = line.from - 1;
            let open = !facts.folded.headings.contains(&before);
            let note = frame.note.clone();
            let rails = facts.metrics.toggle_rail + facts.metrics.level_rail + RAIL_GAP * 2.;
            let offset = if facts.is_editing() { rails } else { px(20.) };
            place(
                frame.column.left() + flow.outer_left() - offset + px(1.),
                line.text.center().y - side / 2.,
                Toggle {
                    id: ("heading-toggle", before).into(),
                    open,
                    label: collapse_label(open),
                    side,
                    act: Box::new(move |_, cx| {
                        note.update(cx, |note, cx| note.toggle_section(before, cx));
                    }),
                },
                window,
                cx,
            );
        }
        if settings.collapsible_lists
            && let Some((_, item)) = item_level(flow)
            && let Some(branch) = facts.outline.branches.iter().find(|b| b.line == line.index)
        {
            let before = branch.before;
            let open = !facts.folded.branches.contains(&before);
            let note = frame.note.clone();
            place(
                frame.column.left() + item.text_left - px(24.) - side,
                line.first_row + (line.line_height - side) / 2.,
                Toggle {
                    id: ("list-toggle", before).into(),
                    open,
                    label: branch_label(open),
                    side,
                    act: Box::new(move |window, cx| {
                        note.update(cx, |note, cx| note.toggle_branch(before, window, cx));
                    }),
                },
                window,
                cx,
            );
        }
        if matches!(own.kind, BlockKind::Summary | BlockKind::WholeDetails)
            && !facts.touches_line(line.index)
        {
            let open = facts
                .details(line.index)
                .is_some_and(|details| details.open);
            let view = frame.view.clone();
            let from = line.from;
            let title = if own.kind == BlockKind::WholeDetails {
                own.text_left
            } else {
                own.left
            };
            place(
                frame.column.left() + title - side - px(4.),
                line.text.top() + (own.line_height - side) / 2.,
                Toggle {
                    id: ("details-toggle", from).into(),
                    open,
                    label: collapse_label(open),
                    side,
                    act: Box::new(move |_, cx| {
                        apply(&view, cx, |view| {
                            set_details_open(view.state(), from, !open)
                        });
                    }),
                },
                window,
                cx,
            );
            summaries.extend(summary(frame, line, own));
        }
    }
    widgets.extend(summaries);
    widgets
}

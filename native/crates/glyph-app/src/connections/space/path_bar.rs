use gpui::{AnyElement, Context, Div, FontWeight, SharedString, Stateful, div, prelude::*, px};

use super::{peek::float, view::SpaceView};
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Icon, IconButton, Named as _, text_width},
};

const LONGEST: usize = 5;
const ENDS: usize = 2;
const DETAILS_ROOM: f32 = 250. + 56.;
const STEP_CHARS: (f32, f32) = (6., 18.);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Item {
    Step(usize),
    More(usize),
}

fn items(path: &[usize], is_expanded: bool) -> Vec<Item> {
    let steps = |nodes: &[usize]| nodes.iter().copied().map(Item::Step).collect::<Vec<_>>();
    if is_expanded || path.len() <= LONGEST {
        return steps(path);
    }
    let mut shown = steps(&path[..ENDS]);
    shown.push(Item::More(path.len() - ENDS * 2));
    shown.extend(steps(&path[path.len() - ENDS..]));
    shown
}

impl SpaceView {
    fn step(
        &self,
        node: usize,
        is_end: bool,
        character: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let theme = cx.theme();
        let colors = theme.colors;
        let title = self.graph(cx).nodes[node].title.clone();
        div()
            .id(("path-step", node))
            .named_button(title.clone())
            .debug_selector(move || format!("path-step-{node}"))
            .flex()
            .flex_initial()
            .min_w(character * STEP_CHARS.0)
            .max_w(character * STEP_CHARS.1)
            .h(px(24.))
            .items_center()
            .gap(px(6.))
            .px(px(5.))
            .rounded(theme.radius.md)
            .text_color(colors.text_secondary)
            .cursor_pointer()
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .hover(move |style| style.text_color(colors.text_primary))
            .tab_index(0)
            .inner_focus_ring(cx)
            .when(is_end, |step| {
                step.text_color(colors.text_primary)
                    .font_weight(FontWeight::MEDIUM)
                    .child(
                        div()
                            .flex_none()
                            .size(px(6.))
                            .rounded_full()
                            .bg(colors.interactive_accent),
                    )
            })
            .child(div().min_w_0().truncate().child(SharedString::from(title)))
            .on_click(cx.listener(move |view, _, _, cx| view.select(Some(node), cx)))
    }

    fn more(&self, count: usize, path: Vec<usize>, cx: &mut Context<Self>) -> Stateful<Div> {
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .id("path-more")
            .named_button(t!("connections.more", count = count))
            .debug_selector(|| "path-more".into())
            .flex()
            .flex_none()
            .h(px(24.))
            .items_center()
            .px(px(5.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.xs)
            .text_color(colors.text_tertiary)
            .cursor_pointer()
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .hover(move |style| style.text_color(colors.text_primary))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(t!("connections.more", count = count))
            .on_click(cx.listener(move |view, _, _, cx| {
                view.expanded = Some(path.clone());
                cx.notify();
            }))
    }

    fn path_steps(
        &self,
        character: gpui::Pixels,
        cx: &mut Context<Self>,
    ) -> (Vec<Stateful<Div>>, SharedString) {
        let graph = self.graph(cx);
        if let Some(path) = self.route.steps(&graph) {
            let ends = [path.first().copied(), path.last().copied()];
            let is_expanded = self.expanded.as_ref() == Some(&path);
            let hops = t!("connections.pathHops", count = path.len() - 1);
            let steps = items(&path, is_expanded)
                .into_iter()
                .map(|item| match item {
                    Item::Step(node) => self.step(node, ends.contains(&Some(node)), character, cx),
                    Item::More(count) => self.more(count, path.clone(), cx),
                });
            return (steps.collect(), hops);
        }
        let from = self.route.from(&graph).and_then(|id| graph.position(id));
        let to = self.route.to(&graph).and_then(|id| graph.position(id));
        let hint = match (from, to) {
            (Some(_), Some(_)) => t!("connections.pathNone"),
            (Some(_), None) => t!("connections.pathHint"),
            (None, _) => t!("connections.pathHintNoStart"),
        };
        let shown = from.into_iter().chain(to.filter(|_| from.is_some()));
        let steps = shown.map(|node| self.step(node, true, character, cx));
        (steps.collect(), hint)
    }

    pub(super) fn path_bar(
        &self,
        window: &gpui::Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if !self.is_path_mode() {
            return None;
        }
        let theme = cx.theme();
        let (text, icon) = (theme.scale.text, theme.scale.icon.sm);
        let faint = theme.colors.text_tertiary;
        let character = text_width("0", text.sm, FontWeight::NORMAL, window, cx);
        let (steps, hint) = self.path_steps(character, cx);
        let steps = steps.into_iter().enumerate().flat_map(|(index, step)| {
            let chevron = Icon::new(IconName::ArrowRight01Icon).size(px(12.));
            let chevron = (index > 0).then(|| chevron.color(faint).into_any_element());
            chevron.into_iter().chain([step.into_any_element()])
        });
        let bar = float(cx)
            .relative()
            .top_0()
            .debug_selector(|| "connections-path-bar".into())
            .flex()
            .min_w_0()
            .h(px(32.))
            .items_center()
            .gap(px(6.))
            .pl(px(10.))
            .pr(px(4.))
            .text_size(text.sm)
            .whitespace_nowrap()
            .occlude()
            .child(Icon::new(IconName::Route01Icon).size(icon).color(faint))
            .child(
                div()
                    .id("path-steps")
                    .flex()
                    .min_w_0()
                    .items_center()
                    .gap(px(2.))
                    .overflow_x_scroll()
                    .children(steps),
            )
            .child(
                div()
                    .min_w_0()
                    .truncate()
                    .text_size(text.xs)
                    .text_color(faint)
                    .child(hint),
            )
            .child(
                IconButton::new("clear-path", IconName::Close)
                    .size(px(24.))
                    .color(faint)
                    .hint(t!("connections.pathClear"))
                    .on_click(cx.listener(|view, _, _, cx| {
                        view.route.clear();
                        view.show_route(cx);
                    })),
            );
        let row = div()
            .absolute()
            .top(px(10.))
            .left(px(14.))
            .right(px(DETAILS_ROOM - 14.))
            .flex()
            .child(bar);
        Some(row.into_any_element())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_long_path_folds_its_middle() {
        assert_eq!(items(&[1, 2, 3, 4, 5], false).len(), 5);
        let folded = items(&[1, 2, 3, 4, 5, 6], false);
        let ends = [
            Item::Step(1),
            Item::Step(2),
            Item::More(2),
            Item::Step(5),
            Item::Step(6),
        ];
        assert_eq!(folded, ends);
        assert_eq!(items(&[1, 2, 3, 4, 5, 6], true).len(), 6);
    }
}

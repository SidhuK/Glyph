use gpui::{
    AnyElement, App, AvailableSpace, Bounds, ContentMask, Element, ElementId, GlobalElementId,
    InspectorElementId, LayoutId, Pixels, Style, Window, div, prelude::*, px, relative, size,
};

use super::animate;
use crate::theme::motion::{Curve, UNFOLD};

pub fn unfolding(
    id: impl Into<ElementId>,
    is_open: bool,
    window: &mut Window,
    cx: &mut App,
) -> f32 {
    let target = if is_open { 1. } else { 0. };
    animate(
        (id.into(), "unfolding"),
        target,
        (UNFOLD, Curve::Soft),
        window,
        cx,
    )
}

pub struct Unfold {
    id: ElementId,
    shown: f32,
    content: AnyElement,
}

pub fn unfold(id: impl Into<ElementId>, shown: f32, content: AnyElement) -> Unfold {
    let shown = shown.clamp(0., 1.);
    let content = div().w_full().opacity(shown).child(content);
    Unfold {
        id: id.into(),
        shown,
        content: content.into_any_element(),
    }
}

impl Unfold {
    fn is_whole(&self) -> bool {
        self.shown >= 1.
    }
}

impl Element for Unfold {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        if self.is_whole() {
            return (self.content.request_layout(window, cx), ());
        }
        let height = known_height(id, None, window);
        let style = Style {
            size: size(relative(1.).into(), (height * self.shown).into()),
            flex_shrink: 0.,
            ..Style::default()
        };
        (window.request_layout(style, [], cx), ())
    }

    fn prepaint(
        &mut self,
        id: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        if self.is_whole() {
            known_height(id, Some(bounds.size.height), window);
            self.content.prepaint(window, cx);
            return;
        }
        let space = size(bounds.size.width.into(), AvailableSpace::MinContent);
        let whole = self.content.layout_as_root(space, window, cx);
        known_height(id, Some(whole.height), window);
        window.with_content_mask(Some(ContentMask { bounds }), |window| {
            self.content.prepaint_at(bounds.origin, window, cx);
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        (): &mut (),
        (): &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let mask = (!self.is_whole()).then_some(ContentMask { bounds });
        window.with_content_mask(mask, |window| self.content.paint(window, cx));
    }
}

fn known_height(
    id: Option<&GlobalElementId>,
    measured: Option<Pixels>,
    window: &mut Window,
) -> Pixels {
    let Some(id) = id else {
        return measured.unwrap_or_default();
    };
    window.with_element_state(id, |held: Option<Pixels>, _| {
        let height = measured.or(held).unwrap_or(px(0.));
        (height, height)
    })
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use gpui::{Context, Render, TestAppContext};

    use super::*;
    use crate::app::testing::TestApp;

    struct Folding {
        is_open: bool,
    }

    impl Render for Folding {
        fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
            let shown = unfolding("fold", self.is_open, window, cx);
            let content = div().h(px(200.)).into_any_element();
            let fold = (shown > 0.).then(|| unfold("fold-content", shown, content));
            div()
                .flex()
                .flex_col()
                .child(div().w_full().children(fold))
                .child(
                    div()
                        .debug_selector(|| "below".into())
                        .h(px(10.))
                        .flex_none(),
                )
        }
    }

    #[gpui::test]
    fn folding_starts_from_the_full_height(cx: &mut TestAppContext) {
        let _app = TestApp::start(cx);
        cx.update(|cx| cx.set_reduce_motion(false));
        let (view, cx) = cx.add_window_view(|_, _| Folding { is_open: true });
        cx.run_until_parked();
        let mut below =
            |cx: &mut gpui::VisualTestContext| cx.debug_bounds("below").map(|bounds| bounds.top());
        assert_eq!(below(cx), Some(px(200.)));
        view.update(cx, |view, cx| {
            view.is_open = false;
            cx.notify();
        });
        cx.run_until_parked();
        assert_eq!(below(cx), Some(px(200.)));
        cx.executor().advance_clock(Duration::from_millis(120));
        view.update(cx, |_, cx| cx.notify());
        cx.run_until_parked();
        assert!(below(cx).is_some_and(|top| top > px(0.) && top < px(200.)));
    }
}

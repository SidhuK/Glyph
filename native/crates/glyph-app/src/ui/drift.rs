use gpui::{
    AnyElement, App, Bounds, ContentMask, Element, ElementId, GlobalElementId, InspectorElementId,
    IntoElement, LayoutId, ParentElement as _, Pixels, Point, Styled as _, Window, div,
};

pub struct Drift {
    child: AnyElement,
    shift: Point<Pixels>,
    is_leaving: bool,
}

pub fn drift(child: impl IntoElement, opacity: f32, shift: Point<Pixels>) -> Drift {
    let opacity = opacity.clamp(0., 1.);
    Drift {
        child: div().opacity(opacity).child(child).into_any_element(),
        shift,
        is_leaving: false,
    }
}

impl Drift {
    pub fn leaving(mut self, is_leaving: bool) -> Self {
        self.is_leaving = is_leaving;
        self
    }
}

impl Element for Drift {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, ()) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        let untouchable = self.is_leaving.then(|| ContentMask {
            bounds: Bounds::default(),
        });
        window.with_content_mask(untouchable, |window| {
            window.with_element_offset(self.shift, |window| self.child.prepaint(window, cx));
        });
    }

    fn paint(
        &mut self,
        _: Option<&GlobalElementId>,
        _: Option<&InspectorElementId>,
        _: Bounds<Pixels>,
        _: &mut (),
        _: &mut (),
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

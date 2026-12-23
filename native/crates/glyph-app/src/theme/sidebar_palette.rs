use std::{cell::Cell, rc::Rc};

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, TextStyleRefinement, Window,
};

use super::{
    active::{ActiveTheme as _, own_sidebar, sidebar_switch},
    component_theme,
};

pub struct SidebarPalette {
    switch: Rc<Cell<bool>>,
    previous: bool,
}

impl SidebarPalette {
    pub fn enter(cx: &App) -> Self {
        let switch = sidebar_switch(cx);
        let previous = switch.replace(true);
        Self { switch, previous }
    }
}

impl Drop for SidebarPalette {
    fn drop(&mut self) {
        self.switch.set(self.previous);
    }
}

fn draw_in_sidebar<R>(
    window: &mut Window,
    cx: &mut App,
    draw: impl FnOnce(&mut Window, &mut App) -> R,
) -> R {
    let _palette = SidebarPalette::enter(cx);
    let text = TextStyleRefinement {
        color: Some(cx.theme().colors.text_primary),
        ..Default::default()
    };
    window.with_text_style(Some(text), |window| match own_sidebar(cx).cloned() {
        Some(theme) => component_theme::with_colors_of(&theme, cx, |cx| draw(window, cx)),
        None => draw(window, cx),
    })
}

pub struct SidebarColored(AnyElement);

pub trait SidebarColors: IntoElement + Sized {
    fn in_sidebar_colors(self) -> SidebarColored {
        SidebarColored(self.into_any_element())
    }
}

impl<E: IntoElement> SidebarColors for E {}

impl Element for SidebarColored {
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
        (
            draw_in_sidebar(window, cx, |window, cx| self.0.request_layout(window, cx)),
            (),
        )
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
        draw_in_sidebar(window, cx, |window, cx| self.0.prepaint(window, cx));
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
        draw_in_sidebar(window, cx, |window, cx| self.0.paint(window, cx));
    }
}

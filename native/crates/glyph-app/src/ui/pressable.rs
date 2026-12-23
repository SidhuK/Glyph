use gpui::{
    AnyElement, App, ClickEvent, ElementId, Hsla, InteractiveElement as _, IntoElement,
    ParentElement, RenderOnce, Role, SharedString, StatefulInteractiveElement as _,
    StyleRefinement, Styled, Window, div, prelude::FluentBuilder as _, px,
};
use gpui_base::{Selectable, StyledExt as _};

use super::{
    FocusRing as _, Hint, Hinted as _, HoverFill, HoverFilled as _, Named as _, WindowDrag as _,
    button::ClickHandler, hovering,
};
use crate::theme::ActiveTheme as _;

const DISABLED_OPACITY: f32 = 0.45;

#[derive(IntoElement)]
pub struct Pressable {
    id: ElementId,
    style: StyleRefinement,
    children: Vec<AnyElement>,
    hover_fill: Option<Hsla>,
    hover_ink: Option<Hsla>,
    is_selected: bool,
    is_disabled: bool,
    hint: Option<Hint>,
    selector: Option<SharedString>,
    label: Option<SharedString>,
    toggled: Option<bool>,
    on_click: Option<ClickHandler>,
}

impl Pressable {
    pub fn new(id: impl Into<ElementId>) -> Self {
        Self {
            id: id.into(),
            style: StyleRefinement::default(),
            children: Vec::new(),
            hover_fill: None,
            hover_ink: None,
            is_selected: false,
            is_disabled: false,
            hint: None,
            selector: None,
            label: None,
            toggled: None,
            on_click: None,
        }
    }

    pub fn hover_fill(mut self, fill: Hsla) -> Self {
        self.hover_fill = Some(fill);
        self
    }

    pub fn hover_ink(mut self, ink: Hsla) -> Self {
        self.hover_ink = Some(ink);
        self
    }

    pub fn disabled(mut self, is_disabled: bool) -> Self {
        self.is_disabled = is_disabled;
        self
    }

    pub fn hint(mut self, hint: impl Into<Hint>) -> Self {
        self.hint = Some(hint.into());
        self
    }

    pub fn selector(mut self, selector: impl Into<SharedString>) -> Self {
        self.selector = Some(selector.into());
        self
    }

    pub fn label(mut self, label: impl Into<SharedString>) -> Self {
        self.label = Some(label.into());
        self
    }

    pub fn text(self, text: impl Into<SharedString>) -> Self {
        let text = text.into();
        self.label(text.clone()).child(text)
    }

    pub fn toggled(mut self, is_on: bool) -> Self {
        self.toggled = Some(is_on);
        self
    }

    pub fn on_click(
        mut self,
        handler: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
    ) -> Self {
        self.on_click = Some(std::rc::Rc::new(handler));
        self
    }
}

impl Styled for Pressable {
    fn style(&mut self) -> &mut StyleRefinement {
        &mut self.style
    }
}

impl ParentElement for Pressable {
    fn extend(&mut self, elements: impl IntoIterator<Item = AnyElement>) {
        self.children.extend(elements);
    }
}

impl Selectable for Pressable {
    fn selected(mut self, is_selected: bool) -> Self {
        self.is_selected = is_selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_selected
    }
}

impl RenderOnce for Pressable {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let hover = hovering(self.id.clone(), window, cx);
        let ink_at_rest = self.style.text.color.unwrap_or(window.text_style().color);
        let (fill, ink) = (self.hover_fill, self.hover_ink);
        let radius = cx.theme().radius.md;
        let resting_ink = cx.theme().colors.text_quaternary;
        let selector = self.selector;
        let is_resting = !self.is_selected && !self.is_disabled;
        let rising = fill.filter(|_| is_resting).map(|fill| {
            let corner = self.style.corner_radii.top_left;
            let corner = corner.map_or(radius, |corner| corner.to_pixels(window.rem_size()));
            HoverFill::new(fill, corner)
        });
        div()
            .id(self.id)
            .role(Role::Button)
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .rounded(radius)
            .whitespace_nowrap()
            .refine_style(&self.style)
            .when(self.is_selected, |button| {
                button
                    .when_some(fill, |button, fill| button.bg(fill))
                    .when_some(ink, |button, ink| button.text_color(ink))
            })
            .when_some(selector, |button, selector| {
                button.debug_selector(move || selector.to_string())
            })
            .when_some(rising, |button, rising| button.hover_fill(rising))
            .children(self.children)
            .map(|button| {
                if self.is_disabled {
                    return button.text_color(resting_ink).opacity(DISABLED_OPACITY);
                }
                button
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .when_some(ink.filter(|_| !self.is_selected), |button, ink| {
                        button
                            .text_color(hover.ink(ink_at_rest, ink))
                            .child(hover.marker())
                    })
                    .when_some(self.on_click, |button, handler| {
                        button
                            .keeps_window_still()
                            .on_click(move |event, window, cx| handler(event, window, cx))
                    })
            })
            .role(Role::Button)
            .when_some(self.hint, |button, hint| button.hinted(hint))
            .when_some(self.label, |button, label| button.aria_label(label))
            .when_some(self.toggled, |button, is_on| button.switched(is_on))
    }
}

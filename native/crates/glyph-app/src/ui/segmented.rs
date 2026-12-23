use std::rc::Rc;

use gpui::{
    AnyElement, App, ElementId, FontWeight, IntoElement, RenderOnce, Role, SharedString, Toggled,
    Window, div, prelude::*, px, relative,
};

use super::{FocusRing as _, Hint, Hinted as _};
use crate::theme::ActiveTheme as _;

type ChangeHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

pub struct Segment<T> {
    value: T,
    label: Option<SharedString>,
    preview: Option<AnyElement>,
    hint: Option<Hint>,
}

impl<T> Segment<T> {
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: Some(label.into()),
            preview: None,
            hint: None,
        }
    }

    pub fn preview_only(value: T, preview: impl IntoElement, hint: impl Into<Hint>) -> Self {
        Self {
            value,
            label: None,
            preview: Some(preview.into_any_element()),
            hint: Some(hint.into()),
        }
    }

    pub fn preview(mut self, preview: impl IntoElement) -> Self {
        self.preview = Some(preview.into_any_element());
        self
    }

    pub fn hint(mut self, hint: impl Into<Hint>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

#[derive(IntoElement)]
pub struct SegmentedControl<T: Clone + PartialEq + 'static> {
    id: ElementId,
    value: T,
    segments: Vec<Segment<T>>,
    padding: f32,
    on_change: ChangeHandler<T>,
}

impl<T: Clone + PartialEq + 'static> SegmentedControl<T> {
    pub fn new(
        id: impl Into<ElementId>,
        value: T,
        segments: Vec<Segment<T>>,
        on_change: impl Fn(T, &mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            id: id.into(),
            value,
            segments,
            padding: 4.,
            on_change: Rc::new(on_change),
        }
    }

    pub fn roomy(mut self) -> Self {
        self.padding = 10.;
        self
    }
}

impl<T: Clone + PartialEq + 'static> RenderOnce for SegmentedControl<T> {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let colors = theme.colors;
        let segments = self
            .segments
            .into_iter()
            .enumerate()
            .map(|(index, segment)| {
                let selected = segment.value == self.value;
                let (value, on_change) = (segment.value, self.on_change.clone());
                let name = segment.label.clone();
                div()
                    .id(index)
                    .role(Role::RadioButton)
                    .aria_toggled(Toggled::from(selected))
                    .flex()
                    .flex_col()
                    .items_center()
                    .justify_center()
                    .gap(px(8.))
                    .min_w_0()
                    .py(px(4.))
                    .px(px(self.padding))
                    .rounded(theme.radius.md)
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .when(selected, |item| item.bg(colors.bg_active))
                    .when(!selected, |item| {
                        item.hover(move |style| style.bg(colors.bg_hover))
                    })
                    .children(segment.preview)
                    .children(segment.label.map(|label| {
                        div()
                            .text_size(theme.scale.text.xs)
                            .line_height(relative(1.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(if selected {
                                colors.text_primary
                            } else {
                                colors.text_secondary
                            })
                            .child(label)
                    }))
                    .on_click(move |_, window, cx| {
                        if !selected {
                            on_change(value.clone(), window, cx);
                        }
                    })
                    .when_some(segment.hint, |item, hint| item.hinted(hint))
                    .when_some(name, |item, name| item.aria_label(name))
            });
        div()
            .id(self.id)
            .role(Role::RadioGroup)
            .flex()
            .flex_none()
            .gap(px(12.))
            .children(segments)
    }
}

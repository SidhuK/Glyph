use std::rc::Rc;

use gpui::{
    App, ElementId, FontWeight, IntoElement, RenderOnce, Role, SharedString, Window, div,
    prelude::*, px, relative,
};

use super::{FocusRing as _, HoverFill, HoverFilled as _, Named as _, Pill, PillTrack, animate};
use crate::theme::{
    ActiveTheme as _,
    color::mix,
    motion::{Curve, FAST, SNAPPY},
};

type ChangeHandler<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

pub struct Segment<T> {
    value: T,
    label: SharedString,
}

impl<T> Segment<T> {
    pub fn new(value: T, label: impl Into<SharedString>) -> Self {
        Self {
            value,
            label: label.into(),
        }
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
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let lit: Vec<f32> = self
            .segments
            .iter()
            .enumerate()
            .map(|(index, segment)| {
                let target = if segment.value == self.value { 1. } else { 0. };
                let id = (self.id.clone(), index.to_string());
                animate(id, target, (FAST, Curve::Standard), window, cx)
            })
            .collect();
        let track = PillTrack::default();
        let theme = cx.theme();
        let colors = theme.colors;
        let pill = Pill::new(colors.bg_active, theme.radius.md, SNAPPY);
        let slider = track.pill(pill);
        let segments = self
            .segments
            .into_iter()
            .enumerate()
            .map(|(index, segment)| {
                let selected = segment.value == self.value;
                let (value, on_change) = (segment.value, self.on_change.clone());
                div()
                    .id(index)
                    .relative()
                    .flex()
                    .items_center()
                    .justify_center()
                    .min_w_0()
                    .py(px(4.))
                    .px(px(self.padding))
                    .rounded(theme.radius.md)
                    .border_1()
                    .border_color(gpui::transparent_black())
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .when(selected, |item| item.child(track.mark()))
                    .when(!selected, |item| {
                        item.hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
                    })
                    .role(Role::RadioButton)
                    .switched(selected)
                    .child(
                        div()
                            .text_size(theme.scale.text.xs)
                            .line_height(relative(1.5))
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(mix(
                                colors.text_primary,
                                lit[index] * 100.,
                                colors.text_secondary,
                            ))
                            .child(segment.label.clone()),
                    )
                    .on_click(move |_, window, cx| {
                        if !selected {
                            on_change(value.clone(), window, cx);
                        }
                    })
                    .aria_label(segment.label)
            });
        div()
            .id(self.id)
            .role(Role::RadioGroup)
            .relative()
            .flex()
            .flex_none()
            .gap(px(12.))
            .child(slider)
            .children(segments)
    }
}

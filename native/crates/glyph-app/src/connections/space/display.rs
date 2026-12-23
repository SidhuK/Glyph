use glyph_core::settings::{
    ConnectionsGraphOptions,
    connections_graph::{CONNECTIONS_GRAPH_MIN_CONNECTIONS_MAX, CONNECTIONS_GRAPH_SLIDER_MAX},
};
use gpui::{
    Context, Entity, IntoElement, Render, SharedString, Subscription, Window, div, prelude::*, px,
};

use super::options::Options;
use crate::{
    assets::IconName,
    t,
    theme::ActiveTheme as _,
    ui::{
        FloatingSurface, FocusRing as _, HoverFill, HoverFilled as _, Icon, InputEvent, InputState,
        Named as _, Slider, SliderRange, bare_input, tabular,
    },
};

const WIDTH: f32 = 280.;
const VALUE_WIDTH: f32 = 44.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Field {
    MinConnections,
    NodeSize,
    LinkOpacity,
    LinkThickness,
    Titles,
}

const FIELDS: [Field; 5] = [
    Field::MinConnections,
    Field::NodeSize,
    Field::LinkOpacity,
    Field::LinkThickness,
    Field::Titles,
];

pub struct DisplayPanel {
    options: Entity<Options>,
    inputs: [Entity<InputState>; 5],
    _changes: Vec<Subscription>,
}

impl Field {
    fn id(self) -> &'static str {
        match self {
            Self::MinConnections => "connections-min-connections",
            Self::NodeSize => "connections-node-size",
            Self::LinkOpacity => "connections-link-opacity",
            Self::LinkThickness => "connections-link-thickness",
            Self::Titles => "connections-label-zoom",
        }
    }

    fn label(self) -> SharedString {
        match self {
            Self::MinConnections => t!("connections.minConnections"),
            Self::NodeSize => t!("connections.nodeSize"),
            Self::LinkOpacity => t!("connections.linkOpacity"),
            Self::LinkThickness => t!("connections.linkThickness"),
            Self::Titles => t!("connections.labelZoomThreshold"),
        }
    }

    fn most(self) -> u32 {
        match self {
            Self::MinConnections => CONNECTIONS_GRAPH_MIN_CONNECTIONS_MAX,
            _ => CONNECTIONS_GRAPH_SLIDER_MAX,
        }
    }

    fn of(self, options: &mut ConnectionsGraphOptions) -> &mut u32 {
        match self {
            Self::MinConnections => &mut options.min_connections,
            Self::NodeSize => &mut options.node_size,
            Self::LinkOpacity => &mut options.link_opacity,
            Self::LinkThickness => &mut options.link_thickness,
            Self::Titles => &mut options.label_zoom_threshold,
        }
    }

    fn value(self, options: &ConnectionsGraphOptions) -> u32 {
        *self.of(&mut options.clone())
    }
}

fn typed(text: &str, most: u32) -> u32 {
    let value = text.trim().parse::<f64>().unwrap_or_default();
    value.round().clamp(0., f64::from(most)) as u32
}

impl DisplayPanel {
    pub fn new(options: Entity<Options>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let shown = options.read(cx).shown.clone();
        let inputs = FIELDS.map(|field| {
            let value = field.value(&shown).to_string();
            cx.new(|cx| InputState::new(window, cx).default_value(value))
        });
        let mut changes = vec![cx.observe_in(&options, window, |panel, _, window, cx| {
            panel.follow(window, cx);
        })];
        for (field, input) in FIELDS.into_iter().zip(&inputs) {
            changes.push(
                cx.subscribe_in(
                    input,
                    window,
                    move |panel, input, event, window, cx| match event {
                        InputEvent::Change => {
                            let value = typed(&input.read(cx).value(), field.most());
                            panel.change(field, value, window, cx);
                        }
                        InputEvent::Blur | InputEvent::PressEnter { .. } => {
                            panel.show_value(field, window, cx);
                        }
                        InputEvent::Focus => cx.notify(),
                    },
                ),
            );
        }
        Self {
            options,
            inputs,
            _changes: changes,
        }
    }

    fn show_value(&mut self, field: Field, window: &mut Window, cx: &mut Context<Self>) {
        let value = field.value(&self.options.read(cx).shown).to_string();
        let input = &self.inputs[field as usize];
        if input.read(cx).value().as_ref() != value.as_str() {
            input.update(cx, |input, cx| input.set_value(value, window, cx));
        }
        cx.notify();
    }

    fn follow(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        for field in FIELDS {
            let input = &self.inputs[field as usize];
            let is_typing = gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window);
            if !is_typing {
                self.show_value(field, window, cx);
            }
        }
        cx.notify();
    }

    fn change(&mut self, field: Field, value: u32, window: &mut Window, cx: &mut Context<Self>) {
        self.options.update(cx, |options, cx| {
            let mut next = options.shown.clone();
            *field.of(&mut next) = value;
            options.change(next, window, cx);
        });
    }

    fn row(&self, field: Field, window: &Window, cx: &mut Context<Self>) -> gpui::Div {
        let theme = cx.theme();
        let colors = theme.colors;
        let input = &self.inputs[field as usize];
        let is_focused = gpui::Focusable::focus_handle(input.read(cx), cx).is_focused(window);
        let value = field.value(&self.options.read(cx).shown);
        let range = SliderRange {
            min: 0.,
            max: field.most() as f32,
            step: 1.,
        };
        let number = div()
            .flex()
            .flex_none()
            .items_center()
            .w(px(VALUE_WIDTH))
            .h(px(22.))
            .px(px(6.))
            .border_1()
            .border_color(match is_focused {
                true => colors.border_focus,
                false => colors.border_default,
            })
            .rounded(theme.radius.sm)
            .bg(colors.bg_primary)
            .text_size(theme.scale.text.xs)
            .font_features(tabular())
            .child(
                bare_input(input)
                    .text_right()
                    .line_height(px(20.))
                    .text_size(theme.scale.text.xs),
            );
        div()
            .flex()
            .flex_col()
            .gap(px(6.))
            .px(px(8.))
            .py(px(6.))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(8.))
                    .child(div().flex_1().min_w_0().truncate().child(field.label()))
                    .child(number),
            )
            .child(
                Slider::new(
                    field.id(),
                    value as f32,
                    range,
                    cx.processor(move |panel, value: f32, window, cx| {
                        panel.change(field, value as u32, window, cx);
                    }),
                )
                .slim()
                .named(field.label()),
            )
    }
}

impl Render for DisplayPanel {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let rows = FIELDS.map(|field| self.row(field, window, cx));
        let theme = cx.theme();
        let colors = theme.colors;
        let reset = div()
            .id("reset-connections")
            .named_button(t!("connections.resetDefaults"))
            .debug_selector(|| "reset-connections".into())
            .flex()
            .h(px(28.))
            .items_center()
            .gap(px(8.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .text_color(colors.text_secondary)
            .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
            .hover(move |style| style.text_color(colors.text_primary))
            .tab_index(0)
            .inner_focus_ring(cx)
            .child(Icon::new(IconName::ReloadIcon).size(theme.scale.icon.sm))
            .child(t!("connections.resetDefaults"))
            .on_click(cx.listener(|panel, _, window, cx| {
                panel.options.update(cx, |options, cx| {
                    options.change(ConnectionsGraphOptions::default(), window, cx);
                });
            }));
        FloatingSurface::new()
            .w(px(WIDTH))
            .p(px(6.))
            .children(rows)
            .child(
                div()
                    .mt(px(4.))
                    .pt(px(4.))
                    .border_t_1()
                    .border_color(colors.border_light)
                    .child(reset),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_typed_number_stays_in_range() {
        assert_eq!(typed("140", 100), 100);
        assert_eq!(typed(" 7.6", 12), 8);
        assert_eq!(typed("-4", 12), 0);
        assert_eq!(typed("many", 12), 0);
    }

    #[test]
    fn every_field_has_its_own_input() {
        for (index, field) in FIELDS.into_iter().enumerate() {
            assert_eq!(field as usize, index);
        }
    }
}

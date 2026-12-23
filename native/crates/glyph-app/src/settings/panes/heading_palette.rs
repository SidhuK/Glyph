use glyph_core::settings::editable::editable_setting;
use gpui::{
    Anchor, App, FontWeight, Hsla, IntoElement, SharedString, Window, div, prelude::*, px, relative,
};
use serde_json::json;

use crate::{
    assets::IconName,
    i18n::AppText,
    settings::{
        pane::{Pane, SELECT_MIN_WIDTH},
        parts::pill,
    },
    t,
    theme::{ActiveTheme as _, HeadingPalette, color::fade},
    ui::{
        FloatingSurface, FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _,
        SelectTrigger, popover,
    },
};

const WIDTH: f32 = 360.;

fn preview(colors: [Hsla; 6], cx: &App) -> impl IntoElement + use<> {
    div()
        .flex()
        .flex_none()
        .items_center()
        .gap(px(5.))
        .text_size(cx.theme().scale.text.xs)
        .font_weight(FontWeight::SEMIBOLD)
        .line_height(relative(1.))
        .children(
            colors
                .into_iter()
                .enumerate()
                .map(|(index, color)| div().text_color(color).child(format!("H{}", index + 1))),
        )
}

struct Choice {
    value: String,
    label: SharedString,
    colors: [Hsla; 6],
    is_selected: bool,
}

fn choices(id: &'static str, pane: &Pane, cx: &App) -> Vec<Choice> {
    let selected = pane.value(id, cx);
    let settings = pane.settings(cx);
    let choices = editable_setting(id).map(|setting| setting.choices(settings));
    let choices = choices.unwrap_or_default().into_iter();
    choices
        .map(|choice| {
            let palette = HeadingPalette::from_id(&choice.value).unwrap_or_default();
            Choice {
                label: choice.label(&AppText).into(),
                colors: palette.colors(cx.theme()),
                is_selected: selected == json!(choice.value),
                value: choice.value,
            }
        })
        .collect()
}

fn choice_row(
    index: usize,
    choice: Choice,
    on_pick: impl Fn(String, &mut Window, &mut App) + 'static,
    cx: &App,
) -> gpui::Stateful<gpui::Div> {
    let theme = cx.theme();
    let colors = theme.colors;
    let value = choice.value;
    div()
        .id(index)
        .named_choice(choice.label.clone(), choice.is_selected)
        .flex()
        .items_center()
        .gap(px(10.))
        .px(px(8.))
        .py(px(6.))
        .rounded(theme.radius.md)
        .text_size(theme.scale.text.sm)
        .text_color(colors.text_primary)
        .hover_fill(HoverFill::new(colors.bg_hover, theme.radius.md))
        .tab_index(0)
        .inner_focus_ring(cx)
        .child(div().flex_1().min_w_0().truncate().child(choice.label))
        .child(
            div()
                .flex_none()
                .size(px(14.))
                .when(choice.is_selected, |mark| {
                    mark.child(
                        Icon::new(IconName::Tick02Icon)
                            .size(px(14.))
                            .color(colors.text_secondary),
                    )
                }),
        )
        .child(preview(choice.colors, cx))
        .on_click(move |_, window, cx| on_pick(value.clone(), window, cx))
}

pub(super) fn heading_palette_picker(
    id: &'static str,
    pane: &Pane,
    cx: &App,
) -> impl IntoElement + use<> {
    let current = choices(id, pane, cx);
    let label = current.into_iter().find(|choice| choice.is_selected);
    let label = label.map(|choice| choice.label).unwrap_or_default();
    let pill = pill(cx);
    let trigger = SelectTrigger::filled(label, pill.fill, pill.hovered);
    let pane = pane.clone();
    let picker = popover(id)
        .anchor(Anchor::TopRight)
        .trigger(trigger)
        .content(move |_, _, cx| {
            let popover = cx.entity().downgrade();
            let options = choices(id, &pane, cx).into_iter().enumerate();
            let options: Vec<_> = options
                .map(|(index, choice)| {
                    let (pane, popover) = (pane.clone(), popover.clone());
                    let pick = move |value: String, window: &mut Window, cx: &mut App| {
                        pane.write(id, json!(value), cx);
                        if let Some(popover) = popover.upgrade() {
                            popover.update(cx, |popover, cx| popover.dismiss(window, cx));
                        }
                    };
                    choice_row(index, choice, pick, cx)
                })
                .collect();
            let theme = cx.theme();
            FloatingSurface::new()
                .w(px(WIDTH))
                .p(px(6.))
                .child(
                    div()
                        .px(px(8.))
                        .pt(px(6.))
                        .pb(px(8.))
                        .mb(px(2.))
                        .border_b_1()
                        .border_color(fade(theme.colors.border_light, 68.))
                        .text_size(theme.scale.text.xs)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(theme.colors.text_primary)
                        .child(t!("settings.general:editor.colorfulHeadings.palette.label")),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap(px(2.))
                        .p(px(2.))
                        .children(options),
                )
        });
    div()
        .min_w(px(SELECT_MIN_WIDTH))
        .on_mouse_down(gpui::MouseButton::Left, |_, _, cx| cx.stop_propagation())
        .child(picker)
}

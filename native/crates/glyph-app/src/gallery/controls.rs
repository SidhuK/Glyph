use gpui::{Context, Entity, IntoElement, Render, Window, div, prelude::*, px};

use super::{row, section};
use crate::{
    assets::IconName,
    commands::Command,
    ui::{
        Button, ButtonSize, ButtonVariant, Checkbox, Hint, IconButton, InputState, KeyHint,
        SearchField, Segment, SegmentedControl, Select, SelectOption, Selectable as _, Slider,
        SliderRange, Switch, TextField,
    },
};

pub(super) struct Controls {
    text: Entity<InputState>,
    invalid: Entity<InputState>,
    search: Entity<InputState>,
    enabled: bool,
    amount: f32,
    choice: usize,
}

impl Controls {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        Self {
            text: cx.new(|cx| InputState::new(window, cx).placeholder("Placeholder")),
            invalid: cx.new(|cx| InputState::new(window, cx).default_value("Invalid value")),
            search: cx.new(|cx| InputState::new(window, cx).placeholder("Search")),
            enabled: true,
            amount: 40.,
            choice: 0,
        }
    }

    fn buttons() -> impl IntoElement {
        let variants = [
            ("Primary", ButtonVariant::Primary),
            ("Destructive", ButtonVariant::Destructive),
            ("Outline", ButtonVariant::Outline),
            ("Secondary", ButtonVariant::Secondary),
            ("Ghost", ButtonVariant::Ghost),
            ("Link", ButtonVariant::Link),
        ];
        let sizes = [
            ("Extra small", ButtonSize::ExtraSmall),
            ("Small", ButtonSize::Small),
            ("Medium", ButtonSize::Medium),
            ("Large", ButtonSize::Large),
        ];
        div()
            .flex()
            .flex_col()
            .gap(px(10.))
            .child(row().children(
                variants.map(|(label, variant)| Button::new(label, label).variant(variant)),
            ))
            .child(row().children(sizes.map(|(label, size)| {
                Button::new(label, label)
                    .size(size)
                    .icon(IconName::PlusSignIcon)
            })))
            .child(row().child(Button::new("disabled", "Disabled").disabled(true)))
    }

    fn icon_buttons() -> impl IntoElement {
        row()
            .child(
                IconButton::new("new-note", IconName::PencilEdit02Icon)
                    .hint(Hint::command(Command::NewNote)),
            )
            .child(
                IconButton::new("selected", IconName::Folder01Icon)
                    .selected(true)
                    .hint("Selected"),
            )
            .child(IconButton::new("off", IconName::PinIcon).disabled(true))
            .child(KeyHint::new(vec!["⌘".into(), "⇧".into(), "K".into()]))
    }
}

impl Render for Controls {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let toggle = move |value: bool, _: &mut Window, cx: &mut gpui::App| {
            view.update(cx, |controls, cx| {
                controls.enabled = value;
                cx.notify();
            })
        };
        let view = cx.entity();
        let choose = move |value: usize, _: &mut Window, cx: &mut gpui::App| {
            view.update(cx, |controls, cx| {
                controls.choice = value;
                cx.notify();
            })
        };
        let view = cx.entity();
        let slide = move |value: f32, _: &mut Window, cx: &mut gpui::App| {
            view.update(cx, |controls, cx| {
                controls.amount = value;
                cx.notify();
            })
        };
        let range = SliderRange {
            min: 0.,
            max: 100.,
            step: 5.,
        };
        let segments = ["List", "Board", "Table"].into_iter().enumerate();
        let options = segments
            .clone()
            .map(|(value, label)| SelectOption::new(value, label));
        let segments = segments.map(|(value, label)| Segment::new(value, label));
        div()
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(section("Buttons", Self::buttons(), cx))
            .child(section("Icon buttons", Self::icon_buttons(), cx))
            .child(section("Text field", TextField::new(&self.text), cx))
            .child(section(
                "Invalid",
                TextField::new(&self.invalid).invalid(true),
                cx,
            ))
            .child(section("Search field", SearchField::new(&self.search), cx))
            .child(section(
                "Select",
                Select::new("select", self.choice, options.collect(), choose.clone()).w_full(),
                cx,
            ))
            .child(section(
                "Segmented control",
                SegmentedControl::new("segments", self.choice, segments.collect(), choose)
                    .compact(),
                cx,
            ))
            .child(section(
                "Switch and checkbox",
                row()
                    .child(Switch::new("switch", self.enabled, toggle.clone()))
                    .child(Switch::new("switch-small", self.enabled, toggle.clone()).small())
                    .child(Switch::new("switch-off", false, |_, _, _| {}).disabled(true))
                    .child(Checkbox::new("checkbox", self.enabled, toggle).label("Checkbox")),
                cx,
            ))
            .child(section(
                "Slider",
                Slider::new("slider", self.amount, range, slide),
                cx,
            ))
    }
}

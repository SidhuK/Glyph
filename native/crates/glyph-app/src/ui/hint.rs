use std::{cell::Cell, rc::Rc, time::Duration};

use gpui::{
    AnyView, App, AppContext as _, Bounds, Context, ParentElement, Pixels, Render, SharedString,
    StatefulInteractiveElement, Window, canvas, div, prelude::*, px,
};
use gpui_base::{Placement, TooltipRequest};

use super::{KeyHint, layer::UiLayer};
use crate::{
    commands::{self, Command},
    theme::{ActiveTheme as _, color::mix},
};

pub(super) const SHOW_DELAY: Duration = Duration::from_millis(400);
pub(super) const WARM_PERIOD: Duration = Duration::from_millis(600);
const TRIGGER_GAP: f32 = 6.;

#[derive(Clone, Debug)]
pub struct Hint {
    label: SharedString,
    command: Option<Command>,
    keys: Vec<SharedString>,
    placement: Placement,
}

impl<T: Into<SharedString>> From<T> for Hint {
    fn from(label: T) -> Self {
        Self::new(label)
    }
}

impl Hint {
    pub fn new(label: impl Into<SharedString>) -> Self {
        Self {
            label: label.into(),
            command: None,
            keys: Vec::new(),
            placement: Placement::Bottom,
        }
    }

    pub fn command(command: Command) -> Self {
        Self::new(command.label()).with_command(command)
    }

    pub fn with_command(mut self, command: Command) -> Self {
        self.command = Some(command);
        self
    }

    pub fn with_keys(mut self, keys: Vec<SharedString>) -> Self {
        self.keys = keys;
        self
    }

    pub fn placement(mut self, placement: Placement) -> Self {
        self.placement = placement;
        self
    }

    fn view(&self, cx: &mut App) -> AnyView {
        let shortcut = self
            .command
            .and_then(|command| commands::shortcut_for(command, cx));
        let keys = shortcut.map_or_else(|| self.keys.clone(), |shortcut| shortcut.parts());
        let label = self.label.clone();
        cx.new(|_| HintView { label, keys }).into()
    }
}

struct HintView {
    label: SharedString,
    keys: Vec<SharedString>,
}

impl Render for HintView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let colors = &theme.colors;
        div()
            .flex()
            .items_center()
            .gap(px(8.))
            .h(px(24.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .bg(mix(colors.text_primary, 94., colors.bg_primary))
            .text_color(colors.bg_primary)
            .text_size(theme.scale.text.xs)
            .line_height(theme.scale.text.xs)
            .font_weight(gpui::FontWeight::MEDIUM)
            .whitespace_nowrap()
            .shadow(theme.floating_shadow())
            .child(self.label.clone())
            .when(!self.keys.is_empty(), |hint| {
                hint.child(
                    div()
                        .mr(px(-4.))
                        .child(KeyHint::new(self.keys.clone()).ink(colors.bg_primary)),
                )
            })
    }
}

pub trait Hinted: StatefulInteractiveElement + ParentElement + Sized {
    fn hinted(self, hint: impl Into<Hint>) -> Self {
        let hint = hint.into();
        let label = hint.label.clone();
        let bounds: Rc<Cell<Bounds<Pixels>>> = Rc::default();
        let measured = bounds.clone();
        self.child(
            canvas(move |area, _, _| measured.set(area), |_, _, _, _| {})
                .absolute()
                .inset_0(),
        )
        .aria_label(label)
        .on_hover(move |hovered, window, cx| {
            let Some(tooltips) = UiLayer::tooltips(window, cx) else {
                return;
            };
            if *hovered {
                let hint = hint.clone();
                let request = TooltipRequest::new(bounds.get(), {
                    let hint = hint.clone();
                    move |_, cx| hint.view(cx)
                })
                .with_placement(hint.placement)
                .with_offset(px(TRIGGER_GAP));
                tooltips.update(cx, |tooltips, cx| {
                    tooltips.request_show(request, window, cx)
                });
            } else {
                tooltips.update(cx, |tooltips, cx| tooltips.request_hide(window, cx));
            }
        })
    }
}

impl<T: StatefulInteractiveElement + ParentElement> Hinted for T {}

use gpui::{
    Anchor, App, Context, Entity, Focusable as _, FontWeight, IntoElement, KeyDownEvent, Render,
    RenderOnce, SharedString, Subscription, WeakEntity, Window, div, prelude::*, px,
};

use super::{data::Data, display::DisplayPanel, options::Options, view::SpaceView};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, color::fade},
    ui::{
        FocusRing as _, HoverFill, HoverFilled as _, Icon, InputState, Named as _, Selectable,
        WindowDrag as _, bare_input, popover,
    },
};

const SEARCH_WIDTH: f32 = 200.;
const HEIGHT: f32 = 28.;
const PRESSED: f32 = 14.;
const PANEL_GAP: f32 = 8.;
const DISABLED: f32 = 0.5;
const HEADER_OUTDENT: f32 = -7.;

pub struct Toolbar {
    view: WeakEntity<SpaceView>,
    data: Entity<Data>,
    search: Entity<InputState>,
    panel: Entity<DisplayPanel>,
    is_open: bool,
    _changes: [Subscription; 2],
}

#[derive(IntoElement)]
struct PlainButton {
    id: SharedString,
    icon: IconName,
    label: SharedString,
    is_open: bool,
    is_pressed: bool,
    is_disabled: bool,
}

impl Selectable for PlainButton {
    fn selected(mut self, selected: bool) -> Self {
        self.is_open = selected;
        self
    }

    fn is_selected(&self) -> bool {
        self.is_open
    }
}

impl PlainButton {
    fn frame(self, cx: &App) -> gpui::Stateful<gpui::Div> {
        let theme = cx.theme();
        let colors = theme.colors;
        let selector = self.id.to_string();
        div()
            .id(self.id)
            .named_button(self.label.clone())
            .aria_expanded(self.is_open)
            .debug_selector(move || selector)
            .flex()
            .flex_none()
            .h(px(HEIGHT))
            .items_center()
            .gap(px(6.))
            .px(px(8.))
            .rounded(theme.radius.md)
            .text_size(theme.scale.text.sm)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_secondary)
            .when(
                !self.is_disabled && !self.is_pressed && !self.is_open,
                |button| {
                    let hover = HoverFill::new(colors.bg_hover, theme.radius.md);
                    button.hover_fill(hover.pressed(colors.bg_active))
                },
            )
            .child(Icon::new(self.icon).size(theme.scale.icon.lg))
            .child(self.label)
            .map(|button| {
                if self.is_disabled {
                    return button.opacity(DISABLED);
                }
                let button = button.tab_index(0).inner_focus_ring(cx);
                if self.is_pressed {
                    let accent = colors.interactive_accent;
                    return button.bg(fade(accent, PRESSED)).text_color(accent);
                }
                if self.is_open {
                    return button.bg(colors.bg_active).text_color(colors.text_primary);
                }
                button.hover(move |style| style.text_color(colors.text_primary))
            })
    }
}

impl RenderOnce for PlainButton {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        self.frame(cx)
    }
}

impl Toolbar {
    pub fn new(
        view: WeakEntity<SpaceView>,
        data: &Entity<Data>,
        options: &Entity<Options>,
        search: &Entity<InputState>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        Self {
            view,
            _changes: [
                cx.observe(data, |_, _, cx| cx.notify()),
                cx.observe(search, |_, _, cx| cx.notify()),
            ],
            panel: cx.new(|cx| DisplayPanel::new(options.clone(), window, cx)),
            data: data.clone(),
            search: search.clone(),
            is_open: false,
        }
    }

    fn with_view(
        &self,
        cx: &mut Context<Self>,
        act: impl FnOnce(&mut SpaceView, &mut Context<SpaceView>),
    ) {
        if let Err(error) = self.view.update(cx, act) {
            tracing::debug!(%error, "the connections closed before their toolbar");
        }
    }

    fn pressed(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.with_view(cx, |view, cx| view.pressed(event, window, cx));
        if event.keystroke.key == "escape" {
            cx.stop_propagation();
        }
    }

    fn search_field(&self, disabled: bool, window: &Window, cx: &mut Context<Self>) -> gpui::Div {
        let input = self.search.read(cx);
        let is_empty = input.value().is_empty();
        let is_focused = input.focus_handle(cx).is_focused(window);
        let theme = cx.theme();
        let colors = theme.colors;
        div()
            .debug_selector(|| "connections-search".into())
            .flex()
            .w(px(SEARCH_WIDTH))
            .flex_shrink(1.)
            .min_w_0()
            .overflow_hidden()
            .h(px(HEIGHT))
            .items_center()
            .gap(px(4.))
            .mr(px(4.))
            .px(px(7.))
            .rounded(theme.radius.lg)
            .border_1()
            .border_color(match is_focused {
                true => colors.border_focus,
                false => colors.border_default,
            })
            .bg(colors.bg_primary)
            .keeps_window_still()
            .when(disabled, |field| field.opacity(DISABLED))
            .child(
                Icon::new(IconName::Search01Icon)
                    .size(theme.scale.icon.sm)
                    .color(colors.text_tertiary),
            )
            .child(
                bare_input(&self.search)
                    .disabled(disabled)
                    .text_size(theme.scale.text.base),
            )
            .when(is_empty && !disabled, |field| {
                field.child(
                    div()
                        .flex_none()
                        .font_family(theme.fonts.mono.clone())
                        .text_size(theme.scale.text.xs)
                        .text_color(colors.text_tertiary)
                        .child("⌘F"),
                )
            })
    }
}

impl Render for Toolbar {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bar = div()
            .flex()
            .min_w_0()
            .items_center()
            .justify_end()
            .gap(px(2.))
            .mr(px(HEADER_OUTDENT));
        let data = self.data.read(cx);
        let has_failed = matches!(data.progress, super::data::Progress::Failed(_));
        if data.is_fetching_first() || has_failed {
            return bar;
        }
        let disabled = !data.has_links();
        let is_picking = self
            .view
            .read_with(cx, |view, _| view.is_path_mode())
            .unwrap_or_default();
        let path = PlainButton {
            id: "connections-path".into(),
            icon: IconName::Route01Icon,
            label: t!("connections.path"),
            is_open: false,
            is_pressed: is_picking,
            is_disabled: disabled,
        };
        let path = path
            .frame(cx)
            .keeps_window_still()
            .when(!disabled, |button| {
                button.on_click(cx.listener(move |toolbar, _, window, cx| {
                    toolbar.with_view(cx, |view, cx| {
                        view.set_path_mode(!is_picking, cx);
                        window.focus(&view.focus_handle(cx), cx);
                    });
                    cx.notify();
                }))
            });
        let display = PlainButton {
            id: "connections-display".into(),
            icon: IconName::SlidersHorizontalIcon,
            label: t!("connections.display"),
            is_open: self.is_open,
            is_pressed: false,
            is_disabled: disabled,
        };
        let (toolbar, panel) = (cx.entity(), self.panel.clone());
        let display = match disabled {
            true => display.into_any_element(),
            false => popover("connections-display-popover")
                .offset(px(PANEL_GAP))
                .anchor(Anchor::TopRight)
                .open(self.is_open)
                .on_open_change(move |open, _, cx| {
                    toolbar.update(cx, |toolbar, cx| {
                        toolbar.is_open = *open;
                        cx.notify();
                    });
                })
                .trigger(display)
                .content(move |_, _, _| panel.clone())
                .into_any_element(),
        };
        bar.capture_key_down(cx.listener(|toolbar, event: &KeyDownEvent, window, cx| {
            if !toolbar.is_open {
                toolbar.pressed(event, window, cx);
            }
        }))
        .child(self.search_field(disabled, window, cx))
        .child(path)
        .child(display)
    }
}

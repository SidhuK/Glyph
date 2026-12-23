mod catalog;
mod grid;
mod groups;

use gpui::{
    App, Context, Entity, EventEmitter, FocusHandle, Focusable, IntoElement, KeyDownEvent, Render,
    SharedString, Subscription, Window, div, prelude::*, px,
};
use gpui_base::VirtualListScrollHandle;
use gpui_component::input::{InputEvent, InputState};

pub use catalog::{AppearanceCatalog, appearance_glyph, is_emoji};
pub use groups::{PickerMode, RecentIcons};

use self::groups::{PickerGroup, picker_groups};
use super::{Button, ButtonSize, ButtonVariant, Icon, text_field::bare_input};
use crate::{
    assets::IconName,
    t,
    theme::{ActiveTheme as _, TextColor},
};

const WIDTH: f32 = 304.;
const HEIGHT: f32 = 440.;

#[derive(Clone, Debug, PartialEq)]
pub enum AppearancePickerEvent {
    Icon(SharedString),
    Color(Option<TextColor>),
    Reset,
}

pub struct AppearancePicker {
    icon: Option<SharedString>,
    color: Option<TextColor>,
    allow_emoji: bool,
    show_colors: bool,
    mode: PickerMode,
    query: Entity<InputState>,
    groups: Vec<PickerGroup>,
    highlighted: Option<usize>,
    scroll: VirtualListScrollHandle,
    previous_focus: Option<FocusHandle>,
    _search: Subscription,
}

impl EventEmitter<AppearancePickerEvent> for AppearancePicker {}

impl Focusable for AppearancePicker {
    fn focus_handle(&self, cx: &App) -> FocusHandle {
        self.query.focus_handle(cx)
    }
}

impl AppearancePicker {
    pub fn new(icon: Option<SharedString>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let previous_focus = window.focused(cx);
        let query = cx.new(|cx| InputState::new(window, cx));
        let search = cx.subscribe(&query, |picker, _, event, cx| {
            if matches!(event, InputEvent::Change) {
                picker.refresh(cx);
            }
        });
        let mode = match &icon {
            Some(id) if is_emoji(id) => PickerMode::Emoji,
            _ => PickerMode::Icons,
        };
        let mut picker = Self {
            icon,
            color: None,
            allow_emoji: false,
            show_colors: false,
            mode,
            query,
            groups: Vec::new(),
            highlighted: None,
            scroll: VirtualListScrollHandle::new(),
            previous_focus,
            _search: search,
        };
        picker.set_mode(mode, window, cx);
        picker
    }

    pub fn with_emoji(mut self) -> Self {
        self.allow_emoji = true;
        self
    }

    pub fn with_colors(mut self, color: Option<TextColor>) -> Self {
        self.show_colors = true;
        self.color = color;
        self
    }

    pub fn is_done_after(&self, event: &AppearancePickerEvent) -> bool {
        match event {
            AppearancePickerEvent::Icon(_) => !self.show_colors,
            AppearancePickerEvent::Color(_) => false,
            AppearancePickerEvent::Reset => true,
        }
    }

    pub fn restore_focus(&self, window: &mut Window, cx: &mut App) {
        let is_focused = self.focus_handle(cx).is_focused(window);
        if let Some(previous) = self.previous_focus.as_ref().filter(|_| is_focused) {
            previous.focus(window, cx);
        }
    }

    fn refresh(&mut self, cx: &mut Context<Self>) {
        let query = self.query.read(cx).value();
        let recents = cx.default_global::<RecentIcons>().0.clone();
        self.groups = picker_groups(self.mode, &query, &recents);
        self.highlighted = None;
        cx.notify();
    }

    fn set_mode(&mut self, mode: PickerMode, window: &mut Window, cx: &mut Context<Self>) {
        self.mode = mode;
        let placeholder = match mode {
            PickerMode::Icons => t!("appearancePicker.searchPlaceholder"),
            PickerMode::Emoji => t!("appearancePicker.searchEmojiPlaceholder"),
        };
        self.query.update(cx, |query, cx| {
            query.set_placeholder(placeholder, window, cx);
            query.focus(window, cx);
        });
        self.refresh(cx);
    }

    fn select(&mut self, id: SharedString, cx: &mut Context<Self>) {
        RecentIcons::remember(id.clone(), cx);
        self.icon = Some(id.clone());
        cx.emit(AppearancePickerEvent::Icon(id));
        cx.notify();
    }

    fn set_color(&mut self, color: Option<TextColor>, cx: &mut Context<Self>) {
        self.color = color;
        cx.emit(AppearancePickerEvent::Color(color));
        cx.notify();
    }

    fn reset(&mut self, cx: &mut Context<Self>) {
        self.icon = None;
        self.color = None;
        cx.emit(AppearancePickerEvent::Reset);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        if self.navigate(event.keystroke.key.as_str(), cx) {
            cx.stop_propagation();
        }
    }

    fn render_modes(
        &self,
        reset: Option<Button>,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let modes = [
            (
                PickerMode::Icons,
                "icons",
                t!("appearancePicker.modes.icons"),
            ),
            (
                PickerMode::Emoji,
                "emoji",
                t!("appearancePicker.modes.emoji"),
            ),
        ]
        .map(|(mode, id, label)| {
            let theme = cx.theme();
            let colors = theme.colors;
            let selected = self.mode == mode;
            div()
                .id(id)
                .flex()
                .h(px(34.))
                .items_center()
                .border_b_2()
                .border_color(if selected {
                    colors.text_primary
                } else {
                    gpui::transparent_black()
                })
                .text_color(if selected {
                    colors.text_primary
                } else {
                    colors.text_tertiary
                })
                .hover(move |style| style.text_color(colors.text_primary))
                .font_weight(gpui::FontWeight::MEDIUM)
                .child(label)
                .on_click(
                    cx.listener(move |picker, _, window, cx| picker.set_mode(mode, window, cx)),
                )
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .pl(px(12.))
            .pr(px(8.))
            .border_b_1()
            .border_color(cx.theme().colors.border_light)
            .child(div().flex().flex_1().gap(px(14.)).children(modes))
            .children(reset)
    }

    fn render_search(&self, reset: Option<Button>, cx: &Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(6.))
            .pt(px(8.))
            .px(px(8.))
            .pb(px(2.))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_w_0()
                    .h(px(28.))
                    .items_center()
                    .gap(px(6.))
                    .px(px(8.))
                    .rounded(theme.radius.md)
                    .bg(theme.colors.bg_hover)
                    .child(
                        Icon::new(IconName::Search)
                            .size(theme.scale.icon.sm)
                            .color(theme.colors.text_tertiary),
                    )
                    .child(bare_input(&self.query).text_size(theme.scale.text.sm)),
            )
            .children(reset)
    }
}

impl Render for AppearancePicker {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let resettable = self.icon.is_some() || (self.show_colors && self.color.is_some());
        let mut reset = resettable.then(|| {
            Button::new("reset", t!("appearancePicker.reset"))
                .variant(ButtonVariant::Ghost)
                .size(ButtonSize::ExtraSmall)
                .on_click(cx.listener(|picker, _, _, cx| picker.reset(cx)))
        });
        let modes = self
            .allow_emoji
            .then(|| self.render_modes(reset.take(), cx));
        let search = self.render_search(reset, cx);
        let grid = self.render_grid(cx).into_any_element();
        let colors = self.show_colors.then(|| self.render_colors(cx));
        div()
            .capture_key_down(cx.listener(Self::on_key_down))
            .flex()
            .flex_col()
            .w(px(WIDTH))
            .h(px(HEIGHT))
            .overflow_hidden()
            .text_size(cx.theme().scale.text.sm)
            .children(modes)
            .child(search)
            .child(grid)
            .children(colors)
    }
}

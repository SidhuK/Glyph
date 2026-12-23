use std::time::Duration;

use gpui::{
    AnyElement, App, Context, FontWeight, IntoElement, Pixels, Role, Window, div, point,
    prelude::*, px, rgb, white,
};

use super::{Shell, ShellLayout, ShellSettings};
use crate::{
    assets::IconName,
    commands::{Command, RunCommand},
    t,
    theme::{
        ActiveTheme as _, Theme,
        color::{fade, mix},
        motion::UPDATE,
    },
    ui::{
        FocusRing as _, Hint, Hinted as _, HoverFill, HoverFilled as _, Icon, IconButton,
        Named as _, WindowDrag as _, arrival, drift, text_width,
    },
    updates::Updater,
};

const TOGGLE_LEFT: Pixels = px(78.);
const ZEN_RESERVE: Pixels = if cfg!(target_os = "macos") {
    TOGGLE_LEFT
} else {
    px(0.)
};
const TOGGLE_SIZE: Pixels = px(28.);
const TOGGLE_RESERVE: Pixels = px(10.);
const ACTION_GAP: Pixels = px(6.);
const UPDATE_COLOR: u32 = 0x0070f9;
const UPDATE_ICON: Pixels = px(13.);
const UPDATE_GAP: Pixels = px(3.);
const UPDATE_LEFT: Pixels = px(5.);
const UPDATE_RIGHT: Pixels = px(6.);
const UPDATE_SHIFT: f32 = -6.;

pub(super) fn collapsed_reserve(window: &Window, cx: &App) -> Pixels {
    if ShellSettings::get(cx).zen {
        return ZEN_RESERVE;
    }
    let toggle = if ShellLayout::is_too_narrow(window) {
        TOGGLE_LEFT
    } else {
        TOGGLE_LEFT + TOGGLE_SIZE + TOGGLE_RESERVE
    };
    if Updater::ready_version(cx).is_none() {
        return toggle;
    }
    let label = t!("updates.action");
    let size = cx.theme().scale.text.xs;
    let label = text_width(&label, size, FontWeight::NORMAL, window, cx);
    toggle + ACTION_GAP + UPDATE_LEFT + UPDATE_ICON + UPDATE_GAP + label + UPDATE_RIGHT
}

fn update_button(theme: &Theme, window: &mut Window, cx: &mut App) -> Option<AnyElement> {
    let version = Updater::ready_version(cx)?;
    let shown = arrival("update", UPDATE, Duration::ZERO, window, cx);
    let color = rgb(UPDATE_COLOR).into();
    let hover = mix(color, 82., white());
    let button = div()
        .id("install-update")
        .debug_selector(|| "install-update".into())
        .flex()
        .items_center()
        .gap(UPDATE_GAP)
        .h(px(20.))
        .pl(UPDATE_LEFT)
        .pr(UPDATE_RIGHT)
        .rounded(theme.radius.r8)
        .border(px(0.5))
        .border_color(fade(white(), 28.))
        .bg(color)
        .hover_fill(HoverFill::new(hover, theme.radius.r8))
        .text_color(white())
        .text_size(theme.scale.text.xs)
        .line_height(gpui::relative(1.))
        .keeps_window_still()
        .cursor_pointer()
        .tab_index(0)
        .focus_ring(cx)
        .hinted(Hint::new(t!("updates.installVersion", version = version)))
        .child(
            Icon::new(IconName::Download04Icon)
                .size(UPDATE_ICON)
                .color(white()),
        )
        .named(
            Role::Button,
            t!("updates.installVersion", version = version),
        )
        .child(t!("updates.action"))
        .on_click(|_, window, cx| Updater::install(window, cx));
    let shift = point(px(UPDATE_SHIFT * (1. - shown)), px(0.));
    Some(drift(button, shown, shift).into_any_element())
}

impl Shell {
    pub(super) fn render_window_actions(
        &self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme().clone();
        let update = update_button(&theme, window, cx);
        let centre = (theme.scale.px(48.) + px(6.)) / 2.;
        let layout = self.layout().read(cx);
        let can_toggle = !ShellLayout::is_too_narrow(window);
        let label = if layout.sidebar_hidden(window, cx) {
            t!("sidebar.expand")
        } else {
            t!("sidebar.collapse")
        };
        div()
            .absolute()
            .left(TOGGLE_LEFT)
            .top(centre - TOGGLE_SIZE / 2.)
            .flex()
            .items_center()
            .gap(ACTION_GAP)
            .children(can_toggle.then(|| {
                IconButton::new("toggle-sidebar", IconName::SidebarLeftIcon)
                    .size(TOGGLE_SIZE)
                    .icon_size(theme.scale.icon.lg)
                    .color(theme.colors.text_secondary)
                    .hint(Hint::new(label).with_command(Command::ToggleSidebar))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(RunCommand(Command::ToggleSidebar)), cx)
                    })
            }))
            .children(update)
    }
}

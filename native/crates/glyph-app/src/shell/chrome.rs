use gpui::{
    Context, InteractiveElement, IntoElement, MouseButton, MouseDownEvent, Pixels, div, prelude::*,
    px,
};

use super::Shell;
use crate::{
    assets::IconName,
    commands::{Command, RunCommand},
    t,
    theme::ActiveTheme as _,
    ui::{Hint, IconButton},
};

const TOGGLE_LEFT: Pixels = px(78.);
const TOGGLE_SIZE: Pixels = px(28.);
pub(super) const COLLAPSED_RESERVE: Pixels = px(78. + 28. + 10.);

pub trait DragsWindow: InteractiveElement + Sized {
    fn drags_window(self) -> Self {
        self.on_mouse_down(MouseButton::Left, |event: &MouseDownEvent, window, _| {
            if event.click_count == 2 {
                window.titlebar_double_click();
            } else {
                window.start_window_move();
            }
        })
    }
}

impl<T: InteractiveElement> DragsWindow for T {}

impl Shell {
    pub(super) fn render_window_actions(
        &self,
        collapsed: bool,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let centre = (theme.scale.px(48.) + px(6.)) / 2.;
        let label = if collapsed {
            t!("sidebar.expand")
        } else {
            t!("sidebar.collapse")
        };
        div()
            .absolute()
            .left(TOGGLE_LEFT)
            .top(centre - TOGGLE_SIZE / 2.)
            .child(
                IconButton::new("toggle-sidebar", IconName::SidebarLeftIcon)
                    .size(TOGGLE_SIZE)
                    .icon_size(theme.scale.icon.lg)
                    .color(theme.colors.text_secondary)
                    .hint(Hint::new(label).with_command(Command::ToggleSidebar))
                    .on_click(|_, window, cx| {
                        window.dispatch_action(Box::new(RunCommand(Command::ToggleSidebar)), cx)
                    }),
            )
    }
}

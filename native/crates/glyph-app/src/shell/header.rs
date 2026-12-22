use gpui::{Context, FontWeight, IntoElement, Pixels, Window, div, prelude::*, px};

use super::{Location, Shell, ShellContext, chrome::COLLAPSED_RESERVE, registry};
use crate::{
    commands::{Command, RunCommand},
    t,
    theme::{ActiveTheme as _, Theme, color::fade},
    ui::{FocusRing as _, Hint, Hinted as _, IconButton, Selectable as _, WindowDrag as _},
};

pub(super) const FRAME_GAP: f32 = 6.;
const ACTIONS_RIGHT: f32 = 13.;
const ARROW_FONT: &str = ".SystemUIFont";
const FILE_BAND: f32 = 8.;

pub(super) fn header_band(theme: &Theme) -> (Pixels, Pixels) {
    let height = theme.scale.px(48.);
    if theme.is_framed() {
        (height - px(FRAME_GAP), px(0.))
    } else {
        (height, px(FRAME_GAP))
    }
}

impl Shell {
    pub(super) fn render_header(
        &self,
        context: &ShellContext,
        after_collapsed_sidebar: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let location = context.navigation.read(cx).current();
        let title = match &location {
            Some(Location::File(path)) => {
                Some(self.render_breadcrumbs(path, cx).into_any_element())
            }
            Some(Location::Section(_)) | None => None,
        };
        let is_file = title.is_some();
        let controls = location.is_some().then(|| self.render_history(context, cx));
        let actions = self.render_header_actions(context, location.as_ref(), window, cx);
        let theme = cx.theme();
        let (height, top) = header_band(theme);
        let inset = theme.scale.px(12.) + px(1.);
        let left = if after_collapsed_sidebar {
            inset.max(COLLAPSED_RESERVE)
        } else {
            inset
        };
        div()
            .id("shell-header")
            .drags_window()
            .flex()
            .flex_none()
            .w_full()
            .h(height)
            .items_center()
            .gap(px(8.))
            .pt(top)
            .pl(left)
            .pr(px(ACTIONS_RIGHT))
            .when(is_file, |header| header.mb(px(FILE_BAND)))
            .children(controls)
            .child(div().flex().flex_1().min_w_0().children(title))
            .child(actions)
    }

    fn render_history(
        &self,
        context: &ShellContext,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let colors = theme.colors;
        let button = |id: &'static str, arrow: &'static str, label, command, enabled: bool| {
            let ink = if enabled {
                colors.text_tertiary
            } else {
                fade(colors.text_primary, 40.)
            };
            div()
                .id(id)
                .flex()
                .size(px(28.))
                .items_center()
                .justify_center()
                .rounded(theme.radius.md)
                .font_family(ARROW_FONT)
                .text_size(theme.scale.text.sm)
                .font_weight(FontWeight::MEDIUM)
                .text_color(ink)
                .child(arrow)
                .focus_ring(cx)
                .keeps_window_still()
                .when(enabled, |button| {
                    button
                        .hover(move |style| {
                            style.bg(colors.bg_hover).text_color(colors.text_primary)
                        })
                        .active(move |style| style.bg(colors.bg_active))
                        .on_click(move |_, window, cx| {
                            window.dispatch_action(Box::new(RunCommand(command)), cx)
                        })
                })
                .hinted(Hint::new(label).with_command(command))
        };
        let navigation = context.navigation.read(cx);
        div()
            .flex()
            .flex_none()
            .child(button(
                "go-back",
                "←",
                t!("tabs.goBack"),
                Command::GoBackNote,
                navigation.tabs().can_go_back(),
            ))
            .child(button(
                "go-forward",
                "→",
                t!("tabs.goForward"),
                Command::GoForwardNote,
                navigation.tabs().can_go_forward(),
            ))
    }

    fn render_header_actions(
        &self,
        context: &ShellContext,
        location: Option<&Location>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let items = registry::header_items(context, window, cx);
        let open = context.layout.read(cx).panel();
        let panels = registry::panels(location, cx).into_iter().map(|panel| {
            let layout = context.layout.clone();
            let hint = Hint::new((panel.label)());
            let hint = match panel.command {
                Some(command) => hint.with_command(command),
                None => hint,
            };
            IconButton::new(("panel", panel.id as usize), panel.icon)
                .selected(open == Some(panel.id))
                .hint(hint)
                .on_click(move |_, _, cx| {
                    layout.update(cx, |layout, cx| layout.toggle_panel(panel.id, cx));
                })
        });
        div()
            .flex()
            .flex_none()
            .items_center()
            .gap(px(2.))
            .children(items)
            .children(panels.collect::<Vec<_>>())
    }
}

use gpui::{
    AnyElement, AnyView, Context, FontWeight, IntoElement, Pixels, Role, Window, div, prelude::*,
    px,
};

use super::{PaneArea, PaneSnapshot};
use crate::{
    commands::Command,
    shell::{Location, chrome::collapsed_reserve, columns::Columns, registry},
    t,
    theme::{ActiveTheme as _, Theme, color::fade},
    ui::{
        FocusRing as _, Hint, Hinted as _, HoverFill, HoverFilled as _, IconButton,
        Selectable as _, WindowDrag as _,
    },
};

pub(in crate::shell) const FRAME_GAP: f32 = 6.;
const ACTIONS_RIGHT: f32 = 13.;
const DISABLED_OPACITY: f32 = 0.5;
const ARROW_FONT: &str = ".SystemUIFont";
const FILE_BAND: f32 = 8.;
const BANNER_HEIGHT: f32 = 44.;
const BANNER_INSET: f32 = 16.;

pub(in crate::shell) fn header_band(theme: &Theme) -> (Pixels, Pixels) {
    let height = theme.scale.px(48.);
    if theme.is_framed() {
        (height - px(FRAME_GAP), px(0.))
    } else {
        (height, px(FRAME_GAP))
    }
}

impl PaneArea {
    pub(super) fn render_header(
        &mut self,
        pane: &PaneSnapshot,
        is_split: bool,
        banner: Option<AnyView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let file = match &pane.location {
            Some(Location::File(path)) => Some(path.clone()),
            Some(Location::Section(_)) | None => None,
        };
        let is_file = file.is_some();
        let crumbs = file.map(|path| self.render_crumbs(pane, &path, window, cx));
        let strip = self.render_strip(pane, window, cx);
        let history = self.render_history(pane, cx);
        let actions = self.render_actions(pane, window, cx);
        let columns = Columns::shown(&self.context, window, cx);
        let after_sidebar = columns.sidebar.is_none() && columns.list.is_none();
        let theme = cx.theme();
        let (height, top) = header_band(theme);
        let inset = theme.scale.px(12.) + px(1.);
        let left = if after_sidebar {
            inset.max(collapsed_reserve(window, cx))
        } else {
            inset
        };
        let (inline, below) = match strip {
            Some(_) => (None, banner),
            None => (banner, None),
        };
        let header = div()
            .id("pane-header")
            .when(!is_split, |header| header.drags_window())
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
            .child(history)
            .children(crumbs)
            .children(strip)
            .child(div().flex_1().min_w_0().children(inline))
            .child(actions);
        let Some(below) = below else {
            return header.into_any_element();
        };
        let banner = div()
            .id("pane-banner")
            .flex()
            .w_full()
            .h(px(BANNER_HEIGHT))
            .items_center()
            .px(px(BANNER_INSET))
            .when(!is_split, |banner| banner.drags_window())
            .child(div().flex_1().min_w_0().child(below));
        div()
            .flex()
            .flex_col()
            .flex_none()
            .child(header)
            .child(banner)
            .into_any_element()
    }

    fn render_history(
        &self,
        pane: &PaneSnapshot,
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
            let (navigation, pane) = (self.context.navigation.clone(), pane.id.clone());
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
                .when(enabled, |button| {
                    let fill = HoverFill::new(colors.bg_hover, theme.radius.md);
                    button.hover_fill(fill.pressed(colors.bg_active))
                })
                .child(arrow)
                .role(Role::Button)
                .when(enabled, |button| button.tab_index(0))
                .inner_focus_ring(cx)
                .keeps_window_still()
                .when(!enabled, |button| button.opacity(DISABLED_OPACITY))
                .when(enabled, |button| {
                    button
                        .hover(move |style| style.text_color(colors.text_primary))
                        .on_click(move |_, _, cx| {
                            navigation.update(cx, |navigation, cx| {
                                navigation.change(cx, |tabs| {
                                    if command == Command::GoBackNote {
                                        tabs.go_back_in_pane(&pane);
                                    } else {
                                        tabs.go_forward_in_pane(&pane);
                                    }
                                });
                            });
                        })
                })
                .hinted(Hint::new(label).with_command(command))
        };
        div()
            .flex()
            .flex_none()
            .child(button(
                "go-back",
                "←",
                t!("tabs.goBack"),
                Command::GoBackNote,
                pane.back,
            ))
            .child(button(
                "go-forward",
                "→",
                t!("tabs.goForward"),
                Command::GoForwardNote,
                pane.forward,
            ))
    }

    fn render_actions(
        &self,
        pane: &PaneSnapshot,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> impl IntoElement + use<> {
        let items = match &pane.location {
            Some(Location::File(path)) => registry::header_items(&self.context, path, window, cx),
            Some(Location::Section(_)) | None => Vec::new(),
        };
        let open = self.context.layout.read(cx).panel();
        let panels = registry::panels(pane.location.as_ref(), cx)
            .into_iter()
            .filter(|panel| (panel.button_at)(pane.location.as_ref()))
            .map(|panel| {
                let layout = self.context.layout.clone();
                let hint = Hint::new((panel.label)());
                let hint = match panel.command {
                    Some(command) => hint.with_command(command),
                    None => hint,
                };
                IconButton::new(("panel", panel.id as usize), panel.icon)
                    .selected(open == Some(panel.id))
                    .toggled(open == Some(panel.id))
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

use gpui::{App, FontWeight, IntoElement, RenderOnce, Role, Window, div, prelude::*, px};

use crate::{
    commands::{Command, RunCommand, shortcut_for},
    t,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Named as _},
};

const SHORTCUT_MARK: &str = "\u{0}";
const BLOCK_WIDTH: f32 = 420.;
const PROMPT_HEIGHT: f32 = 32.;

#[derive(IntoElement)]
pub(super) struct MainEmptyState;

fn open_palette(window: &mut Window, cx: &mut App) {
    window.dispatch_action(Box::new(RunCommand(Command::OpenCommandPalette)), cx);
}

impl RenderOnce for MainEmptyState {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let shortcut = shortcut_for(Command::OpenCommandPalette, cx);
        let theme = cx.theme();
        let colors = theme.colors;
        let inset = theme.scale.px(20.);
        let prompt = match shortcut {
            Some(shortcut) => {
                let text =
                    t!("emptyState.commandPalettePrompt").replace("<shortcut/>", SHORTCUT_MARK);
                let (before, after) = text.split_once(SHORTCUT_MARK).unwrap_or((&text, ""));
                let parts = shortcut
                    .parts()
                    .into_iter()
                    .enumerate()
                    .map(|(index, part)| {
                        div()
                            .flex()
                            .gap(px(3.))
                            .when(index > 0, |key| {
                                key.child(div().text_color(colors.text_tertiary).child("+"))
                            })
                            .child(part)
                    });
                let badge = div()
                    .id("open-palette")
                    .named(Role::Button, t!("emptyState.openCommandPalette"))
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .flex()
                    .h(px(20.))
                    .min_w(px(20.))
                    .px(px(6.))
                    .gap(px(3.))
                    .items_center()
                    .justify_center()
                    .rounded(theme.radius.sm)
                    .bg(colors.bg_hover)
                    .text_size(theme.scale.text.xs)
                    .font_weight(FontWeight::MEDIUM)
                    .cursor_pointer()
                    .hover_fill(HoverFill::new(colors.bg_active, theme.radius.sm))
                    .hover(move |style| style.text_color(colors.text_primary))
                    .children(parts)
                    .on_click(|_, window, cx| open_palette(window, cx));
                div()
                    .flex()
                    .h(px(PROMPT_HEIGHT))
                    .items_center()
                    .gap(px(8.))
                    .child(before.trim().to_owned())
                    .child(badge)
                    .child(after.trim().to_owned())
                    .into_any_element()
            }
            None => div()
                .id("open-palette")
                .named(Role::Button, t!("emptyState.openCommandPalette"))
                .tab_index(0)
                .inner_focus_ring(cx)
                .cursor_pointer()
                .child(t!("emptyState.openCommandPalette"))
                .on_click(|_, window, cx| open_palette(window, cx))
                .into_any_element(),
        };
        div().relative().flex_1().min_h_0().child(
            div()
                .absolute()
                .bottom(inset)
                .left(inset)
                .right(inset)
                .flex()
                .justify_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap(theme.scale.px(12.))
                        .w_full()
                        .max_w(px(BLOCK_WIDTH))
                        .text_size(theme.scale.text.base)
                        .line_height(theme.scale.leading(theme.scale.text.base, 1.5))
                        .text_color(colors.text_secondary)
                        .child(prompt)
                        .child(
                            div()
                                .text_size(theme.scale.text.xs)
                                .line_height(theme.scale.leading(theme.scale.text.xs, 1.5))
                                .text_color(colors.text_tertiary)
                                .child(t!("welcome.tagline")),
                        ),
                ),
        )
    }
}

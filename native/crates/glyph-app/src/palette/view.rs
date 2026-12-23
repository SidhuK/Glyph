use glyph_core::palette::{PaletteScope, PaletteTarget, parse_palette_query};
use gpui::{
    AnyElement, App, Context, Focusable as _, IntoElement, MouseButton, Pixels, Render, Window,
    div, prelude::*, px,
};

use super::{
    PaletteLaunch,
    quick::QUICK_LIST_HEIGHT,
    state::{Palette, Step},
};
use crate::{
    theme::{ActiveTheme as _, Theme},
    ui::SheetFrame,
};

const TOP: f32 = 0.15;
const WIDTH: f32 = 600.;
const WIDTH_WITH_PANE: f32 = 840.;
const NARROW_WINDOW: f32 = 920.;
const PANE_WIDTH: f32 = 360.;
const PANE_SHARE: f32 = 0.42;
pub(super) const HEADER_HEIGHT: f32 = 52.;
pub(super) const FOOTER_HEIGHT: f32 = 32.;
const LIST_HEIGHT: f32 = 520.;

pub(super) fn line_height(theme: &Theme) -> Pixels {
    (theme.scale.text.base * 1.4).round()
}

pub(super) fn meta_line_height(theme: &Theme) -> Pixels {
    (theme.scale.text.xs * 1.4).round()
}

pub(super) struct SheetSize {
    pub width: Pixels,
    pub list_height: Pixels,
    pub pane: Option<Pixels>,
}

impl Palette {
    fn has_command_pane(&self, cx: &App) -> bool {
        let picks_command = self
            .selected_result()
            .is_some_and(|result| matches!(result.target, PaletteTarget::Command(_)));
        let in_commands = parse_palette_query(&self.query(cx)).scope == PaletteScope::Commands;
        self.launch == PaletteLaunch::Search && (picks_command || in_commands)
    }

    fn has_side_pane(&self, cx: &App) -> bool {
        !self.is_secret(cx) && (self.preview_path().is_some() || self.has_command_pane(cx))
    }

    pub(super) fn size(&self, window: &Window, cx: &App) -> SheetSize {
        if self.is_quick() {
            return SheetSize {
                width: window.viewport_size().width,
                list_height: px(QUICK_LIST_HEIGHT),
                pane: None,
            };
        }
        let viewport = window.viewport_size();
        let is_narrow = viewport.width <= px(NARROW_WINDOW);
        let has_pane = !is_narrow && self.has_side_pane(cx);
        let bars = px(HEADER_HEIGHT + FOOTER_HEIGHT);
        if has_pane {
            let width = px(WIDTH_WITH_PANE).min(viewport.width - px(48.));
            let height = px(560.).min(viewport.height * 0.72).round();
            return SheetSize {
                width,
                list_height: height - bars,
                pane: Some(px(PANE_WIDTH).min(width * PANE_SHARE).round()),
            };
        }
        let tallest = px(620.).min(viewport.height * 0.85 - px(32.));
        let list = px(LIST_HEIGHT).min(viewport.height * 0.85 - px(94.));
        SheetSize {
            width: px(WIDTH).min(viewport.width - px(32.)),
            list_height: list.min(tallest - bars).max(px(0.)).round(),
            pane: None,
        }
    }

    pub(super) fn frame(&self, window: &Window, cx: &App) -> SheetFrame {
        let top = (window.viewport_size().height * TOP).round();
        SheetFrame::new(self.size(window, cx).width).top(top)
    }

    fn results_view(&mut self, window: &mut Window, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let size = self.size(window, cx);
        let list = if self.is_secret(cx) {
            super::secret::reveal(cx)
        } else {
            self.list(&size, window, cx)
        };
        let pane = size.pane.map(|width| {
            div()
                .flex_none()
                .w(width)
                .h_full()
                .overflow_hidden()
                .border_l_1()
                .border_color(cx.theme().colors.border_light)
                .child(match self.preview_path() {
                    Some(_) => self.note_pane(cx),
                    None => self.command_pane(cx),
                })
        });
        let body = div()
            .flex()
            .min_h_0()
            .overflow_hidden()
            .when(size.pane.is_some(), |body| body.h(size.list_height))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .when(size.pane.is_some(), |list| list.h_full())
                    .child(list),
            )
            .children(pane);
        vec![
            match self.is_quick() {
                true => self.quick_bar(cx).into_any_element(),
                false => self.search_bar(cx).into_any_element(),
            },
            body.into_any_element(),
            self.footer(cx).into_any_element(),
        ]
    }
}

impl Render for Palette {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.step {
            None => self.results_view(window, cx),
            Some(Step::Setting(_)) => self.setting_step(window, cx),
            Some(Step::Template(template)) => {
                let template = template.clone();
                vec![self.template_step(&template, cx)]
            }
        };
        let theme = cx.theme();
        div()
            .id("command-palette")
            .key_context("CommandPalette")
            .track_focus(&self.input.focus_handle(cx))
            .flex()
            .flex_col()
            .w_full()
            .text_size(theme.scale.text.base)
            .text_color(theme.colors.text_primary)
            .on_mouse_down(MouseButton::Left, |_, window, _| window.prevent_default())
            .children(content)
    }
}

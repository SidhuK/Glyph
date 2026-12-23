use std::rc::Rc;

use gpui::{App, FontWeight, IntoElement, RenderOnce, SharedString, Window, div, prelude::*, px};

use super::{CONTROL_HEIGHT, SettingsButton, Tone, error_notice, pill};
use crate::{
    assets::IconName,
    theme::ActiveTheme as _,
    ui::{FocusRing as _, HoverFill, HoverFilled as _, Icon, Named as _},
};

const MAX_WIDTH: f32 = 236.;
const BROWSE_HEIGHT: f32 = 22.;

type Handler = Rc<dyn Fn(&mut Window, &mut App)>;

struct Clear {
    label: SharedString,
    hint: SharedString,
    on_clear: Handler,
}

#[derive(IntoElement)]
pub(in crate::settings) struct FolderBox {
    path: SharedString,
    is_empty: bool,
    browse: SharedString,
    on_browse: Handler,
    clear: Option<Clear>,
    error: Option<SharedString>,
}

impl FolderBox {
    pub fn new(
        path: SharedString,
        browse: SharedString,
        on_browse: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        Self {
            path,
            is_empty: false,
            browse,
            on_browse: Rc::new(on_browse),
            clear: None,
            error: None,
        }
    }

    pub fn empty(mut self, is_empty: bool) -> Self {
        self.is_empty = is_empty;
        self
    }

    pub fn on_clear(
        mut self,
        label: SharedString,
        hint: SharedString,
        on_clear: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Self {
        self.clear = Some(Clear {
            label,
            hint,
            on_clear: Rc::new(on_clear),
        });
        self
    }

    pub fn error(mut self, error: Option<SharedString>) -> Self {
        self.error = error;
        self
    }
}

impl RenderOnce for FolderBox {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let pill = pill(cx);
        let clear = self.clear.map(|clear| {
            let on_clear = clear.on_clear;
            SettingsButton::new("clear-folder", clear.label, move |window, cx| {
                on_clear(window, cx);
            })
            .tone(Tone::Text)
            .hint(clear.hint)
        });
        let error = self.error.map(|error| error_notice(error, cx));
        let theme = cx.theme();
        let colors = theme.colors;
        let (on_box, on_browse) = (self.on_browse.clone(), self.on_browse);
        let ink = if self.is_empty {
            colors.text_tertiary
        } else {
            colors.text_primary
        };
        let browse = div()
            .id("browse")
            .flex()
            .flex_none()
            .h(px(BROWSE_HEIGHT))
            .px(px(8.))
            .items_center()
            .rounded(theme.radius.sm)
            .bg(pill.fill)
            .hover_fill(HoverFill::new(pill.hovered, theme.radius.sm))
            .text_size(theme.scale.text.xs)
            .font_weight(FontWeight::MEDIUM)
            .text_color(colors.text_primary)
            .tab_index(0)
            .focus_ring(cx)
            .named_button(format!("{}: {}", self.browse, self.path))
            .child(self.browse)
            .on_click(move |_, window, cx| {
                cx.stop_propagation();
                on_browse(window, cx);
            });
        div()
            .flex()
            .flex_col()
            .min_w_0()
            .gap(px(8.))
            .child(
                div()
                    .flex()
                    .min_w_0()
                    .items_center()
                    .justify_end()
                    .gap(px(8.))
                    .children(clear)
                    .child(
                        div()
                            .id("folder")
                            .flex()
                            .min_w_0()
                            .max_w(px(MAX_WIDTH))
                            .h(px(CONTROL_HEIGHT))
                            .pl(px(8.))
                            .pr(px(3.))
                            .items_center()
                            .gap(px(6.))
                            .border_1()
                            .border_color(colors.border_default)
                            .rounded(theme.radius.md)
                            .bg(colors.bg_primary)
                            .hover(move |style| style.border_color(colors.border_strong))
                            .child(
                                Icon::new(IconName::Folder01Icon)
                                    .size(px(14.))
                                    .color(colors.text_tertiary),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_size(theme.scale.text.sm)
                                    .text_color(ink)
                                    .child(self.path),
                            )
                            .child(browse)
                            .on_click(move |_, window, cx| on_box(window, cx)),
                    ),
            )
            .children(error)
    }
}

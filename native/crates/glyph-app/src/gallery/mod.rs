mod controls;
mod overlays;
mod values;

use gpui::{
    App, AppContext as _, Context, Entity, FontWeight, IntoElement, Render, SharedString, Window,
    div, prelude::*, px, size,
};

use self::{controls::Controls, overlays::Overlays, values::Values};
use crate::{
    app,
    platform::window_options,
    theme::{ActiveTheme as _, Appearance, CornerStyle, Theme, ThemeMode},
    ui::{Segment, SegmentedControl, Select, SelectOption},
    windows::window_backdrop,
};

struct Gallery {
    controls: Entity<Controls>,
    overlays: Entity<Overlays>,
    values: Entity<Values>,
}

pub fn open(cx: &mut App) {
    let bounds = (size(px(1280.), px(860.)), size(px(680.), px(460.)));
    let options = window_options("Glyph", bounds, window_backdrop(cx).appearance(), cx);
    app::open_window(options, cx, |window, cx| {
        cx.new(|cx| Gallery {
            controls: cx.new(|cx| Controls::new(window, cx)),
            overlays: cx.new(|cx| Overlays::new(window, cx)),
            values: cx.new(|cx| Values::new(window, cx)),
        })
    });
}

fn section(
    title: impl Into<SharedString>,
    content: impl IntoElement,
    cx: &App,
) -> impl IntoElement {
    let theme = cx.theme();
    div()
        .flex()
        .flex_col()
        .gap(px(10.))
        .child(
            div()
                .text_size(theme.scale.text.xs)
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(theme.colors.text_tertiary)
                .child(title.into()),
        )
        .child(content)
}

fn row() -> gpui::Div {
    div().flex().flex_wrap().items_center().gap(px(10.))
}

impl Gallery {
    fn theme_controls(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let theme = cx.theme();
        let appearance = theme.appearance;
        let themes = theme.definitions(appearance).into_iter();
        let options = themes
            .map(|theme| SelectOption::new(theme.id, theme.label))
            .collect();
        let modes = [ThemeMode::Light, ThemeMode::Dark, ThemeMode::System];
        row()
            .child(
                div().w(px(220.)).child(
                    Select::new("theme", theme.id.clone(), options, move |id, _, cx| {
                        Theme::update_settings(cx, |settings| match appearance {
                            Appearance::Light => settings.light_theme = id,
                            Appearance::Dark => settings.dark_theme = id,
                        });
                    })
                    .w_full(),
                ),
            )
            .child(SegmentedControl::new(
                "mode",
                theme.settings.mode,
                modes.map(|mode| Segment::new(mode, mode.id())).into(),
                |mode, _, cx| Theme::update_settings(cx, |settings| settings.mode = mode),
            ))
            .child(SegmentedControl::new(
                "corners",
                theme.settings.corners,
                CornerStyle::ALL
                    .map(|style| Segment::new(style, style.id()))
                    .into(),
                |style, _, cx| Theme::update_settings(cx, |settings| settings.corners = style),
            ))
    }
}

impl Render for Gallery {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let controls = self.theme_controls(cx);
        let theme = cx.theme();
        let column = || div().flex().flex_col().flex_1().min_w_0().gap(px(22.));
        div()
            .id("gallery")
            .size_full()
            .overflow_y_scroll()
            .bg(theme.colors.bg_primary)
            .text_color(theme.colors.text_primary)
            .text_size(theme.scale.text.base)
            .p(px(28.))
            .flex()
            .flex_col()
            .gap(px(22.))
            .child(controls)
            .child(
                div()
                    .flex()
                    .gap(px(32.))
                    .child(column().child(self.controls.clone()))
                    .child(column().child(self.values.clone()))
                    .child(column().child(self.overlays.clone())),
            )
    }
}

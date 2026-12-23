use glyph_core::settings::{ThemeMode, WindowFrame};
use gpui::{
    AnyElement, App, Background, BoxShadow, Div, Hsla, IntoElement, Pixels, div, linear_color_stop,
    linear_gradient, point, prelude::*, px, relative,
};

use crate::theme::{
    ActiveTheme as _,
    color::{fade, hex, mix},
    ring,
};

const LIGHTS: [(u32, f32); 3] = [(0xff6b63, 72.), (0xf5bf4f, 76.), (0x58c76b, 72.)];
const LIGHTS_ON_WHITE: [f32; 3] = [82., 86., 82.];

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Backdrop {
    Themed,
    Light,
    Dark,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Layout {
    Default,
    Folio,
}

fn slope(from: Hsla, to: Hsla) -> Background {
    linear_gradient(165., linear_color_stop(from, 0.), linear_color_stop(to, 1.))
}

fn drop_shadow(y: f32, blur: f32, percent: f32) -> BoxShadow {
    BoxShadow {
        color: gpui::black().opacity(percent / 100.),
        offset: point(px(0.), px(y)),
        blur_radius: px(blur / 2.),
        spread_radius: px(0.),
        inset: false,
    }
}

fn line(color: Hsla) -> Div {
    div().flex_none().h(px(3.)).rounded_full().bg(color)
}

impl Backdrop {
    fn fill(self, cx: &App) -> Background {
        let theme = cx.theme();
        let colors = &theme.colors;
        match self {
            Self::Light => slope(hex(0xffffff), hex(0xeef0f4)),
            Self::Dark => slope(hex(0x2a2a30), hex(0x141418)),
            Self::Themed if theme.is_dark() => slope(
                mix(colors.bg_secondary, 90., gpui::white()),
                mix(colors.bg_tertiary, 88., colors.bg_primary),
            ),
            Self::Themed => slope(
                mix(colors.bg_primary, 88., gpui::white()),
                mix(colors.bg_secondary, 82., colors.bg_primary),
            ),
        }
    }

    fn shadow(self, cx: &App) -> Vec<BoxShadow> {
        let theme = cx.theme();
        match self {
            Self::Light => vec![
                ring(1., gpui::black().opacity(0.08)),
                drop_shadow(1., 3., 8.),
            ],
            Self::Dark => vec![
                ring(1., gpui::white().opacity(0.08)),
                drop_shadow(2., 6., 28.),
            ],
            Self::Themed if theme.is_dark() => vec![drop_shadow(2., 6., 28.)],
            Self::Themed => vec![
                ring(1., fade(theme.colors.border_default, 52.)),
                drop_shadow(1., 3., 10.),
            ],
        }
    }

    fn line_color(self, cx: &App) -> Hsla {
        match self {
            Self::Light => gpui::black().opacity(0.12),
            Self::Dark => gpui::white().opacity(0.16),
            Self::Themed => fade(cx.theme().colors.text_tertiary, 24.),
        }
    }

    fn lights(self, cx: &App) -> Div {
        let base = match self {
            Self::Light => gpui::white(),
            Self::Dark => hex(0x141418),
            Self::Themed => cx.theme().colors.bg_primary,
        };
        let lights = LIGHTS.iter().zip(LIGHTS_ON_WHITE);
        div()
            .flex()
            .flex_none()
            .gap(px(3.))
            .children(lights.map(|((color, percent), on_white)| {
                let percent = if self == Self::Light {
                    on_white
                } else {
                    *percent
                };
                div()
                    .size(px(4.))
                    .rounded_full()
                    .bg(mix(hex(*color), percent, base))
            }))
    }

    fn content(self, button_radius: Pixels, cx: &App) -> Div {
        let color = self.line_color(cx);
        let colors = &cx.theme().colors;
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap(px(5.))
            .px(px(6.))
            .pt(px(5.))
            .pb(px(6.))
            .overflow_hidden()
            .child(self.lights(cx))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .flex_1()
                    .min_h_0()
                    .gap(px(3.))
                    .child(line(color))
                    .child(line(color).w(relative(0.68)))
                    .child(
                        div()
                            .mt_auto()
                            .ml_auto()
                            .w(relative(0.42))
                            .h(px(6.))
                            .rounded(button_radius.min(px(3.)))
                            .bg(mix(colors.interactive_accent, 72., colors.bg_primary)),
                    ),
            )
    }

    pub fn pane(self, radius: Pixels, cx: &App) -> AnyElement {
        self.content(radius, cx)
            .rounded(radius)
            .bg(self.fill(cx))
            .shadow(self.shadow(cx))
            .into_any_element()
    }
}

pub(super) fn mode_preview(mode: ThemeMode, cx: &App) -> AnyElement {
    let radius = cx.theme().radius.md;
    let backdrop = match mode {
        ThemeMode::Light => Backdrop::Light,
        ThemeMode::Dark => Backdrop::Dark,
        ThemeMode::System => {
            let half = |backdrop: Backdrop| {
                backdrop
                    .content(px(3.), cx)
                    .w(relative(0.5))
                    .bg(backdrop.fill(cx))
            };
            return div()
                .flex()
                .size_full()
                .rounded(radius)
                .shadow(vec![
                    ring(1., gpui::black().opacity(0.1)),
                    drop_shadow(1., 3., 10.),
                ])
                .child(half(Backdrop::Light).rounded_l(radius))
                .child(half(Backdrop::Dark).rounded_r(radius))
                .into_any_element();
        }
    };
    backdrop.pane(radius, cx)
}

struct Workspace {
    dim: Hsla,
    side: Hsla,
    seam: Hsla,
    accent: Hsla,
    title: Hsla,
}

impl Workspace {
    fn new(cx: &App) -> Self {
        let colors = &cx.theme().colors;
        Self {
            dim: fade(colors.text_tertiary, 24.),
            side: fade(colors.bg_tertiary, 78.),
            seam: fade(colors.border_light, 58.),
            accent: fade(colors.interactive_accent, 58.),
            title: fade(colors.text_secondary, 34.),
        }
    }

    fn column(&self, share: f32) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_none()
            .w(relative(share))
            .gap(px(2.))
            .px(px(2.))
            .py(px(3.))
    }

    fn sidebar(&self) -> Div {
        self.column(0.24)
            .child(line(self.accent))
            .child(line(self.dim))
            .child(line(self.dim).w(relative(0.68)))
    }

    fn editor(&self) -> Div {
        div()
            .flex()
            .flex_col()
            .flex_1()
            .min_w_0()
            .gap(px(2.))
            .px(px(3.))
            .py(px(4.))
            .child(line(self.title).w(relative(0.54)).mb(px(1.)))
            .child(line(self.dim))
            .child(line(self.dim).w(relative(0.68)))
    }

    fn pane(&self, columns: Vec<Div>, fill: Option<Hsla>, cx: &App) -> AnyElement {
        let backdrop = Backdrop::Themed;
        div()
            .flex()
            .flex_col()
            .size_full()
            .gap(px(3.))
            .p(px(5.))
            .rounded(cx.theme().radius.md)
            .bg(backdrop.fill(cx))
            .shadow(backdrop.shadow(cx))
            .child(backdrop.lights(cx))
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .overflow_hidden()
                    .rounded(px(2.))
                    .when_some(fill, |workspace, fill| workspace.bg(fill))
                    .children(columns),
            )
            .into_any_element()
    }
}

pub(super) fn layout_preview(layout: Layout, cx: &App) -> AnyElement {
    let space = Workspace::new(cx);
    let colors = &cx.theme().colors;
    let sidebar = space.sidebar();
    let mut columns = vec![sidebar.bg(space.side).border_r_1().border_color(space.seam)];
    if layout == Layout::Folio {
        let note = |color| line(color).h(px(4.));
        columns.push(
            space
                .column(0.32)
                .bg(fade(colors.bg_secondary, 44.))
                .border_r_1()
                .border_color(space.seam)
                .child(line(space.dim).mb(px(1.)))
                .child(note(space.accent))
                .child(note(fade(colors.text_tertiary, 16.))),
        );
    }
    columns.push(space.editor());
    space.pane(columns, None, cx)
}

pub(super) fn window_preview(frame: WindowFrame, cx: &App) -> AnyElement {
    let space = Workspace::new(cx);
    let colors = &cx.theme().colors;
    let info = space
        .column(0.22)
        .child(line(space.dim).w(relative(0.68)))
        .child(line(space.dim));
    if frame == WindowFrame::Frame {
        let editor = space
            .editor()
            .my(px(2.))
            .rounded(px(2.))
            .bg(colors.bg_primary)
            .shadow(vec![ring(1., fade(colors.border_default, 72.))]);
        return space.pane(vec![space.sidebar(), editor, info], Some(space.side), cx);
    }
    let sidebar = space.sidebar();
    let columns = vec![
        sidebar.bg(space.side).border_r_1().border_color(space.seam),
        space.editor(),
        info.bg(space.side).border_l_1().border_color(space.seam),
    ];
    space.pane(columns, None, cx)
}

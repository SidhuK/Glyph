use std::time::Duration;

use gpui::{
    Animation, AnimationExt as _, BoxShadow, Context, Hsla, IntoElement, MouseButton, ObjectFit,
    Render, Window, div, img, point, prelude::*, px,
};

use crate::{
    theme::{color::hex, motion::Curve},
    ui::WindowDrag as _,
};

const ICON_SIZE: f32 = 48.;
const REACH: f32 = 14.;
const BLOOM: Duration = Duration::from_millis(720);
const CLICKS: usize = 3;
const SPARK: f32 = 7.;

struct Spark {
    color: u32,
    at: (f32, f32),
    from: (f32, f32),
    to: (f32, f32),
}

const FIELD: f32 = ICON_SIZE + 2. * REACH;
const SPARKS: [Spark; 3] = [
    Spark {
        color: 0x3b86f7,
        at: (0.18 * FIELD, 0.12 * FIELD),
        from: (18., 16.),
        to: (-2., -5.),
    },
    Spark {
        color: 0xeb4c46,
        at: (0.86 * FIELD - SPARK, 0.82 * FIELD - SPARK),
        from: (-18., -14.),
        to: (3., 4.),
    },
    Spark {
        color: 0xf09343,
        at: (0.72 * FIELD - SPARK, 0.08 * FIELD),
        from: (-5., 20.),
        to: (7., -5.),
    },
];

#[derive(Default)]
pub(super) struct GlyphBloom {
    bloom: Option<usize>,
}

fn mix(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

fn fades(progress: f32, peak: f32) -> f32 {
    if progress < peak {
        progress / peak
    } else {
        1. - Curve::OutQuint.sample((progress - peak) / (1. - peak))
    }
}

fn halo(color: Hsla, blur: f32, spread: f32) -> Vec<BoxShadow> {
    vec![BoxShadow {
        color,
        offset: point(px(0.), px(0.)),
        blur_radius: px(blur / 2.),
        spread_radius: px(spread),
        inset: false,
    }]
}

fn sparks(progress: f32) -> impl Iterator<Item = gpui::Div> {
    let flown = Curve::OutQuint.sample(progress);
    SPARKS.iter().map(move |spark| {
        let color = hex(spark.color);
        let scale = mix(0.4, 1., flown);
        let inset = SPARK * (1. - scale) / 2.;
        div()
            .absolute()
            .left(px(spark.at.0
                + mix(spark.from.0, spark.to.0, flown)
                + inset))
            .top(px(spark.at.1
                + mix(spark.from.1, spark.to.1, flown)
                + inset))
            .size(px(SPARK * scale))
            .rounded_full()
            .opacity(fades(progress, 0.25))
            .shadow(halo(color, 12., 0.))
    })
}

impl GlyphBloom {
    pub fn start(&mut self, cx: &mut Context<Self>) {
        let next = self.bloom.unwrap_or_default() + 1;
        self.bloom = Some(next);
        cx.notify();
        cx.spawn(async move |bloom, cx| {
            cx.background_executor().timer(BLOOM).await;
            let ended = bloom.update(cx, |bloom, cx| {
                if bloom.bloom == Some(next) {
                    bloom.bloom = None;
                    cx.notify();
                }
            });
            if let Err(error) = ended {
                tracing::debug!(%error, "the welcome screen closed before its bloom ended");
            }
        })
        .detach();
    }

    #[cfg(test)]
    pub fn is_blooming(&self) -> bool {
        self.bloom.is_some()
    }
}

impl Render for GlyphBloom {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let bloom = self.bloom.map(|bloom| {
            div()
                .absolute()
                .top(px(-REACH))
                .left(px(-REACH))
                .size(px(FIELD))
                .rounded_full()
                .with_animation(
                    ("glyph-bloom", bloom),
                    Animation::new(BLOOM),
                    |field, progress| {
                        let glow = hex(0xf09343).opacity(0.18 * fades(progress, 0.35));
                        field
                            .opacity(fades(progress, 0.35))
                            .shadow(halo(glow, 24., mix(-12., 14., progress)))
                            .children(sparks(progress))
                    },
                )
        });
        div()
            .id("glyph-bloom-trigger")
            .keeps_window_still()
            .relative()
            .size(px(ICON_SIZE))
            .mb(px(16.))
            .cursor_pointer()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|bloom, event: &gpui::MouseDownEvent, _, cx| {
                    if event.click_count == CLICKS {
                        bloom.start(cx);
                    }
                }),
            )
            .child(
                img("images/glyph-app-icon-96.png")
                    .size_full()
                    .object_fit(ObjectFit::Contain),
            )
            .children(bloom)
    }
}

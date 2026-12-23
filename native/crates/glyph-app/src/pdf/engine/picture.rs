use std::sync::Arc;

use gpui::RenderImage;
use hayro::{
    PixmapSettings, RenderCache, RenderSettings, hayro_interpret::InterpreterSettings,
    hayro_syntax::page::Page, render, vello_cpu::color::palette::css::WHITE,
};
use image::{Frame, RgbaImage};

const LONGEST_SIDE: f32 = 8192.;
const MOST_PIXELS: f32 = 32_000_000.;

fn fitted(width: f32, height: f32, scale: f32) -> f32 {
    let side = LONGEST_SIDE / width.max(height);
    let area = (MOST_PIXELS / (width * height)).sqrt();
    scale.min(side).min(area)
}

pub fn draw<'a>(
    page: &'a Page<'a>,
    cache: &RenderCache<'a>,
    settings: &InterpreterSettings,
    scale: f32,
) -> Result<Arc<RenderImage>, String> {
    let (width, height) = page.render_dimensions();
    let is_drawable = width.is_finite() && height.is_finite() && width > 0. && height > 0.;
    if !is_drawable {
        return Err("the page has no size".into());
    }
    let scale = fitted(width, height, scale);
    let (pixel_width, pixel_height) = (
        (width * scale).round().max(1.),
        (height * scale).round().max(1.),
    );
    let look = PixmapSettings {
        x_scale: (pixel_width + 0.01) / width,
        y_scale: (pixel_height + 0.01) / height,
        bg_color: WHITE,
    };
    let drawn = render(page, cache, settings, &RenderSettings::default(), &look);
    let (width, height) = (u32::from(drawn.width()), u32::from(drawn.height()));
    let mut pixels = drawn.data_as_u8_slice().to_vec();
    for pixel in pixels.as_chunks_mut::<4>().0 {
        pixel.swap(0, 2);
    }
    let picture = RgbaImage::from_raw(width, height, pixels).ok_or("the page has no pixels")?;
    Ok(Arc::new(RenderImage::new(vec![Frame::new(picture)])))
}

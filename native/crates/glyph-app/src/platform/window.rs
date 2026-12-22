use gpui::{
    App, Bounds, Pixels, SharedString, Size, TitlebarOptions, WindowBackgroundAppearance,
    WindowBounds, WindowOptions, point, px, size,
};

pub const MAIN_WINDOW_SIZE: Size<Pixels> = size(px(800.), px(600.));
pub const MAIN_WINDOW_MIN: Size<Pixels> = size(px(680.), px(460.));
pub const TRAFFIC_LIGHTS_WIDTH: Pixels = if cfg!(target_os = "macos") { px(66.) } else { px(0.) };
const TRAFFIC_LIGHTS_LEFT: Pixels = px(12.);
const TRAFFIC_LIGHTS_TOP: Pixels = px(21.);
const APP_ID: &str = "com.karatsidhu.glyph";

pub fn window_options(
    title: impl Into<SharedString>,
    (initial, minimum): (Size<Pixels>, Size<Pixels>),
    background: WindowBackgroundAppearance,
    cx: &App,
) -> WindowOptions {
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, initial, cx))),
        window_min_size: Some(minimum),
        titlebar: Some(TitlebarOptions {
            title: Some(title.into()),
            appears_transparent: true,
            traffic_light_position: Some(point(TRAFFIC_LIGHTS_LEFT, TRAFFIC_LIGHTS_TOP)),
        }),
        app_owns_titlebar_drag: true,
        window_background: background,
        app_id: Some(APP_ID.into()),
        ..WindowOptions::default()
    }
}

use gpui::App;

use crate::assets::AppAssets;

pub fn launch(start: impl FnOnce(&mut App) + 'static) {
    gpui_platform::application()
        .with_assets(AppAssets)
        .run(start);
}

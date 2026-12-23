use glyph_core::settings::AppIcon;
use gpui::AssetSource as _;

use crate::{assets::AppAssets, platform::show_app_icon, t};

pub fn icon_picture(icon: AppIcon) -> String {
    match icon {
        AppIcon::Default => "images/glyph-app-icon.png".to_owned(),
        icon => format!("images/app-icons/{icon}.png"),
    }
}

pub(super) fn show(icon: AppIcon) {
    let is_default = icon == AppIcon::Default;
    let is_dev = cfg!(debug_assertions);
    let badge = (is_default && is_dev).then(|| t!("menu:app.devBadge"));
    let picture = if is_default && !is_dev {
        Ok(None)
    } else {
        AppAssets.load(&icon_picture(icon))
    };
    let shown = picture
        .map_err(|error| error.to_string())
        .and_then(|picture| show_app_icon(picture.as_deref(), badge.as_deref()));
    if let Err(error) = shown {
        tracing::error!(%error, "could not change the app icon");
    }
}

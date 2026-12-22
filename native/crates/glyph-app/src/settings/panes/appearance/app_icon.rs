use glyph_core::settings::{AppIcon, app_settings::APP_ICON, setting_write};
use gpui::{App, IntoElement, div, img, prelude::*, px};

use super::text;
use crate::{
    settings::{
        pane::Pane,
        parts::{Section, hovered_ring, selected_ring},
    },
    theme::ActiveTheme as _,
    ui::{FocusRing as _, Hint, Hinted as _},
};

const ID: &str = "appearance-app-icon";

fn picture(icon: AppIcon) -> String {
    match icon {
        AppIcon::Default => "images/glyph-app-icon.png".to_owned(),
        icon => format!("images/app-icons/{icon}.png"),
    }
}

fn icon_tile(icon: AppIcon, pane: &Pane, cx: &App) -> impl IntoElement + use<> {
    let is_selected = pane.settings(cx).ui.app_icon == icon;
    let (selected, hovered) = (selected_ring(cx), hovered_ring(cx));
    let pane = pane.clone();
    div()
        .id(icon.as_str())
        .flex()
        .size(px(36.))
        .items_center()
        .justify_center()
        .rounded(cx.theme().radius.md)
        .tab_index(0)
        .focus_ring(cx)
        .map(|tile| {
            if is_selected {
                return tile.shadow(selected);
            }
            tile.hover(move |style| style.shadow(hovered))
        })
        .child(img(picture(icon)).size(px(32.)))
        .on_click(move |_, _, cx| {
            if !is_selected {
                pane.save(cx, move |core, _| setting_write(core, &APP_ICON, &icon));
            }
        })
        .hinted(Hint::new(text(&format!("appIcon.{icon}"))))
}

pub(super) fn app_icon_section(pane: &Pane, cx: &App) -> Section {
    let tiles = AppIcon::ALL.iter().map(|icon| icon_tile(*icon, pane, cx));
    let tiles: Vec<_> = tiles.collect();
    Section::new(text("appIcon.sectionTitle")).row(
        pane.row(ID, text("appIcon.title"), cx)
            .help(text("appIcon.description"))
            .control(
                div()
                    .flex()
                    .flex_none()
                    .gap(px(8.))
                    .mr(px(-6.))
                    .children(tiles),
            ),
    )
}

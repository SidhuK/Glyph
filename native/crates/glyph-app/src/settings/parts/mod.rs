mod button;
mod field;
mod folder;
mod info;
mod label;
mod notice;
mod picker;
mod row;
mod section;
mod status;

pub(super) use button::{SettingsButton, Tone};
pub(super) use field::{NumberField, text_box};
pub(super) use folder::FolderBox;
pub(super) use info::info_hint;
pub(super) use label::{Label, help_text};
pub(super) use notice::{error_notice, success_notice};
pub(super) use picker::{Tile, TilePicker, hovered_ring, selected_ring};
pub(super) use row::{ROW_GROUP, RowPlace, SettingsRow};
pub(super) use section::Section;
pub(super) use status::{StatusTone, status_pill, value_text};

use gpui::{App, Hsla};

use crate::theme::{
    ActiveTheme as _,
    color::{fade, mix},
};

pub(super) const CONTROL_HEIGHT: f32 = 28.;
pub(super) const ROW_INSET: f32 = 14.;

#[derive(Clone, Copy)]
pub(super) struct Pill {
    pub fill: Hsla,
    pub hovered: Hsla,
}

pub(super) fn pill(cx: &App) -> Pill {
    let theme = cx.theme();
    let colors = &theme.colors;
    let (fill, hovered) = if theme.is_dark() {
        (colors.bg_active, fade(colors.text_primary, 14.))
    } else {
        (colors.bg_hover, colors.bg_active)
    };
    let card = card_fill(cx);
    Pill {
        fill: card.blend(fill),
        hovered: card.blend(hovered),
    }
}

pub(super) fn card_fill(cx: &App) -> Hsla {
    let theme = cx.theme();
    let colors = &theme.colors;
    if theme.is_dark() {
        mix(colors.text_primary, 2.5, colors.bg_primary)
    } else {
        colors.bg_inset
    }
}

mod developer_card;
mod hero;
mod updates;

use glyph_core::settings::app_settings::{COMMUNITY_INVITE, DEVELOPER_MODE};
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, Window, div, prelude::*, px};

use crate::{
    community::{CommunityTiles, TileLayout},
    settings::{pane::Pane, parts::Section},
    t,
    updates::Updater,
};

pub(super) struct AboutPane {
    pane: Pane,
    tiles: Entity<CommunityTiles>,
    shows_developer: bool,
}

impl AboutPane {
    pub fn new(pane: Pane, cx: &mut Context<Self>) -> Self {
        Updater::forget_outcome(cx);
        Self {
            pane,
            tiles: cx.new(|cx| CommunityTiles::new(TileLayout::Card, cx)),
            shows_developer: false,
        }
    }

    fn community(&self, cx: &Context<Self>) -> Section {
        let is_invited = self.pane.settings(cx).ui.community_invite;
        let invite = self.pane.app_toggle(
            "about-community-invite",
            t!("settings.general:about.community.invite.label"),
            is_invited,
            &COMMUNITY_INVITE,
            cx,
        );
        Section::new(t!("settings.general:about.community.sectionTitle"))
            .description(t!("settings.general:about.community.description"))
            .element(
                div()
                    .px(px(14.))
                    .pt(px(12.))
                    .pb(px(4.))
                    .child(self.tiles.clone()),
            )
            .row(invite.help(t!("settings.general:about.community.invite.description")))
    }

    fn advanced(&self, cx: &Context<Self>) -> Section {
        let is_developer = self.pane.settings(cx).ui.developer_mode;
        let developer = self.pane.app_toggle(
            "about-developer-mode",
            t!("settings.general:about.developerMode.label"),
            is_developer,
            &DEVELOPER_MODE,
            cx,
        );
        Section::new(t!("settings.general:about.developerMode.sectionTitle"))
            .row(developer.help(t!("settings.general:about.developerMode.description")))
    }
}

impl Render for AboutPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = vec![
            self.hero(window, cx).into_any_element(),
            self.community(cx).into_any_element(),
            updates::section(&self.pane, cx).into_any_element(),
            self.advanced(cx).into_any_element(),
        ];
        super::frame(&self.pane, content, cx)
    }
}

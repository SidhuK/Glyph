mod dialog;
mod hero;
mod how_to;
mod how_to_parts;
mod invite;
mod motion;
mod page;
mod tile_parts;
mod tiles;

#[cfg(test)]
mod tests;

use glyph_core::community_invite::{
    CommunityAction, CommunityInviteState, community_action_record, community_invite_state,
};
use gpui::{App, AppContext as _, Context, Entity, EventEmitter, Global, Hsla, Window};

use crate::{app::core, t, theme::color::hex, ui::report_error};

pub use invite::offer_invite;
pub use tiles::{CommunityTiles, TileLayout};

const STAR: u32 = 0xf5b84a;
const DISCORD: u32 = 0x5865f2;

pub struct Community {
    state: CommunityInviteState,
}

pub struct ActionDone(pub CommunityAction);

struct SharedCommunity(Entity<Community>);

impl Global for SharedCommunity {}
impl EventEmitter<ActionDone> for Community {}

fn brand(action: CommunityAction) -> Hsla {
    hex(match action {
        CommunityAction::Starred => STAR,
        CommunityAction::Joined => DISCORD,
    })
}

fn link(action: CommunityAction) -> &'static str {
    match action {
        CommunityAction::Starred => "https://github.com/SidhuK/Glyph",
        CommunityAction::Joined => "https://discord.gg/cNqrBfFx7D",
    }
}

impl Community {
    pub fn shared(cx: &mut App) -> Entity<Self> {
        if !cx.has_global::<SharedCommunity>() {
            let community = cx.new(Self::load);
            cx.set_global(SharedCommunity(community));
        }
        cx.global::<SharedCommunity>().0.clone()
    }

    fn load(cx: &mut Context<Self>) -> Self {
        let core = core(cx).clone();
        let loaded = cx.background_spawn(async move { community_invite_state(&core) });
        cx.spawn(async move |community, cx| {
            let state = loaded.await;
            community.update(cx, |community, cx| community.show(state, cx))
        })
        .detach();
        Self {
            state: CommunityInviteState::default(),
        }
    }

    fn show(&mut self, state: CommunityInviteState, cx: &mut Context<Self>) {
        self.state = state;
        cx.notify();
    }

    pub fn is_done(&self, action: CommunityAction) -> bool {
        match action {
            CommunityAction::Starred => self.state.starred,
            CommunityAction::Joined => self.state.joined,
        }
    }

    pub fn act(&mut self, action: CommunityAction, window: &mut Window, cx: &mut Context<Self>) {
        cx.open_url(link(action));
        let core = core(cx).clone();
        let saved = cx.background_spawn(async move { community_action_record(&core, action) });
        cx.spawn_in(window, async move |community, cx| {
            let saved = saved.await;
            let shown = community.update_in(cx, |community, window, cx| match saved {
                Ok(state) => {
                    community.show(state, cx);
                    cx.emit(ActionDone(action));
                }
                Err(error) => report_error(t!("community.errors.saveFailed"), &error, window, cx),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the window closed before the choice was saved");
            }
        })
        .detach();
    }
}

use std::collections::HashSet;

use chrono::Utc;
use glyph_core::community_invite::community_invite_claim;
use gpui::{App, AppContext as _, Global, Window, WindowId, px};
use gpui_component::WindowExt as _;

use super::dialog::InviteDialog;
use crate::{
    app::{core, settings},
    shell::{ShellSettings, shell_in},
    ui::{SheetFrame, open_sheet},
};

const WIDTH: f32 = 540.;
const WINDOW_MARGIN: f32 = 32.;
const RADIUS: f32 = 20.;

#[derive(Default)]
struct AskedWindows(HashSet<WindowId>);

impl Global for AskedWindows {}

pub(super) fn may_invite(cx: &App) -> bool {
    settings(cx).ui.community_invite && !ShellSettings::get(cx).zen
}

pub fn offer_invite(window: &mut Window, cx: &mut App) {
    let id = window.window_handle().window_id();
    if ShellSettings::get(cx).zen || !cx.default_global::<AskedWindows>().0.insert(id) {
        return;
    }
    let Some(context) = shell_in(window, cx).and_then(|shell| shell.read(cx).context().cloned())
    else {
        return;
    };
    let now = Utc::now().timestamp_millis();
    let claimed = context.run(cx, move |core, window| {
        community_invite_claim(core, window, now)
    });
    window
        .spawn(cx, async move |cx| {
            let claimed = claimed.await;
            let shown = cx.update(|window, cx| match claimed {
                Ok(true) if may_invite(cx) => open_invite(window, cx),
                Ok(_) => {}
                Err(error) => tracing::warn!(%error, "could not check the community invitation"),
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the window closed before its invitation");
            }
        })
        .detach();
}

pub(super) fn open_invite(window: &mut Window, cx: &mut App) {
    let invite = cx.new(|cx| InviteDialog::new(window, cx));
    let frame = |window: &Window, _: &App| {
        let widest = window.viewport_size().width - px(WINDOW_MARGIN);
        SheetFrame::new(px(WIDTH).min(widest))
            .radius(px(RADIUS))
            .closes_on_escape()
    };
    let id = open_sheet(&invite, window, cx, frame, |_, _| {});
    let close = move |window: &mut Window, cx: &mut App| window.close_dialog_by_id(id, cx);
    invite.update(cx, |invite, cx| invite.opened(close, window, cx));
}

pub(super) fn stop_inviting(window: &mut Window, cx: &mut App) {
    let core = core(cx).clone();
    let saved = cx.background_spawn(async move {
        glyph_core::api::setting_write(
            &core,
            &glyph_core::settings::app_settings::COMMUNITY_INVITE,
            &false,
        )
    });
    window
        .spawn(cx, async move |cx| {
            let Err(error) = saved.await else {
                return;
            };
            let shown = cx.update(|window, cx| {
                let title = crate::t!("community.errors.saveFailed");
                crate::ui::report_error(title, &error, window, cx);
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the window closed before its settings were saved");
            }
        })
        .detach();
}

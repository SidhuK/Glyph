use std::{collections::VecDeque, path::Path};

use futures::channel::oneshot;
use glyph_core::{
    CoreEvent,
    api::{SpaceEntry, deeplink_take_pending},
    deeplink::{
        DeeplinkAction, DeeplinkSource, handle_url, inbox::DeeplinkInbox, is_same_space_path,
    },
    windows::MAIN_WINDOW_LABEL,
};
use gpui::{App, AppContext as _, Global, SharedString, Window};

use super::in_main_window;
use crate::{
    app::{core, core_events},
    commands::{Command, dispatch},
    i18n::AppText,
    licensing::License,
    palette::search_for,
    shell::{context_in, shell_in},
    t,
    ui::Toast,
};

const ERROR_KEY: &str = "glyph-deeplink-error";

#[derive(Default)]
struct Links {
    inbox: DeeplinkInbox,
    waiting: VecDeque<DeeplinkAction>,
    is_running: bool,
}

impl Global for Links {}

pub(super) fn init(cx: &mut App) {
    cx.set_global(Links::default());
    cx.subscribe(&core_events(cx), |_, envelope, cx| {
        let is_link = matches!(
            envelope.event,
            CoreEvent::DeeplinkAction(_) | CoreEvent::DeeplinkError(_)
        );
        if is_link && envelope.target.reaches(MAIN_WINDOW_LABEL) {
            take_pending(cx);
        }
    })
    .detach();
    cx.observe_global::<License>(run_waiting).detach();
}

pub fn follow(link: String, cx: &mut App) {
    let core = core(cx).clone();
    cx.background_spawn(async move { handle_url(&core, &link, DeeplinkSource::Os) })
        .detach();
}

fn take_pending(cx: &mut App) {
    let pending = deeplink_take_pending(core(cx));
    for error in pending.errors {
        if cx.global_mut::<Links>().inbox.is_new(error.id) {
            let message = error.message(&AppText);
            in_main_window(cx, move |window, cx| {
                show_error(Some(message.into()), window, cx)
            });
        }
    }
    let links = cx.global_mut::<Links>();
    for event in pending.actions {
        if links.inbox.is_new(event.id) {
            links.waiting.push_back(event.action);
        }
    }
    run_waiting(cx);
}

fn show_error(description: Option<SharedString>, window: &mut Window, cx: &mut App) {
    let toast = Toast::error(t!("deeplink.openFailed")).key(ERROR_KEY);
    match description {
        Some(description) => toast.description(description),
        None => toast,
    }
    .show(window, cx);
}

fn run_waiting(cx: &mut App) {
    let license = License::get(cx);
    if license.is_locked() || license.is_loading() {
        return;
    }
    let links = cx.global_mut::<Links>();
    if links.is_running {
        return;
    }
    let Some(action) = links.waiting.pop_front() else {
        return;
    };
    links.is_running = true;
    let (done, finished) = oneshot::channel::<()>();
    in_main_window(cx, move |window, cx| {
        let settled = shell_in(window, cx).map(|shell| {
            shell.update(cx, |shell, cx| {
                let space = action.space_path();
                let shown = shell.context().map(|context| context.space.clone());
                if !shown.is_some_and(|shown| is_same_space_path(&shown, space)) {
                    shell.enter_space(Path::new(space), SpaceEntry::Open, window, cx);
                }
                shell.settled()
            })
        });
        window
            .spawn(cx, async move |cx| {
                let _until_done = done;
                if let Some(settled) = settled
                    && settled.await.is_ok()
                    && let Err(error) = cx.update(|window, cx| act(&action, window, cx))
                {
                    tracing::warn!(%error, "the main window closed before a link was followed");
                }
            })
            .detach();
    });
    cx.spawn(async move |cx| {
        let _ended = finished.await;
        cx.update(|cx| {
            cx.global_mut::<Links>().is_running = false;
            run_waiting(cx);
        });
    })
    .detach();
}

fn act(action: &DeeplinkAction, window: &mut Window, cx: &mut App) {
    let context = context_in(window, cx)
        .filter(|context| is_same_space_path(&context.space, action.space_path()));
    let Some(context) = context else {
        return show_error(None, window, cx);
    };
    match action {
        DeeplinkAction::OpenSpace { .. } => {}
        DeeplinkAction::OpenNote { path, .. } => context.open_file(path.clone(), cx),
        DeeplinkAction::Search { q, .. } => search_for(&context, q, window, cx),
        DeeplinkAction::OpenDailyNote { .. } => {
            if let Err(error) = dispatch(Command::OpenDailyNote, cx) {
                show_error(Some(error.to_string().into()), window, cx);
            }
        }
    }
}

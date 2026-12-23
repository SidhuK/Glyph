use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded};
use gpui::{App, QuitMode};

use super::SystemRequest;
use crate::{assets::AppAssets, windows::show_main_window};

fn send(requests: &UnboundedSender<SystemRequest>, request: SystemRequest) {
    if let Err(error) = requests.unbounded_send(request) {
        tracing::error!(%error, "a request from the system arrived after Glyph stopped");
    }
}

pub fn launch(start: impl FnOnce(UnboundedReceiver<SystemRequest>, &mut App) + 'static) {
    let (requests, received) = unbounded();
    #[cfg(target_os = "macos")]
    {
        let requests = requests.clone();
        let asked = super::termination::ask_before_quitting(move || {
            send(&requests, SystemRequest::Quit);
        });
        if let Err(error) = asked {
            tracing::error!(%error, "notes cannot be saved when the system quits Glyph");
        }
    }
    let application = gpui_platform::application()
        .with_assets(AppAssets)
        .with_quit_mode(QuitMode::Explicit);
    application.on_open_urls(move |urls| send(&requests, SystemRequest::Open(urls)));
    application.on_reopen(show_main_window);
    application.run(move |cx| start(received, cx));
}

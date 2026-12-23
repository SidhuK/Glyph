use std::time::Duration;

use glyph_core::api::{LicenseActivateResult, license_activate, license_clear_local};
use gpui::{AppContext as _, Context, Entity, SharedString, Subscription, Task, Window};

use super::{KEY_PLACEHOLDER, License};
use crate::{
    app::core,
    t,
    ui::{InputEvent, InputState},
};

const NOTICE_TIME: Duration = Duration::from_millis(2200);

pub struct Activation {
    key: Entity<InputState>,
    error: Option<SharedString>,
    notice: Option<(SharedString, Task<()>)>,
    working: Option<Task<()>>,
    _events: Subscription,
}

impl Activation {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let key = cx.new(|cx| InputState::new(window, cx).placeholder(KEY_PLACEHOLDER));
        Self {
            _events: cx.subscribe_in(&key, window, |activation, _, event, window, cx| {
                if matches!(event, InputEvent::PressEnter { .. }) {
                    activation.activate(window, cx);
                }
            }),
            key,
            error: None,
            notice: None,
            working: None,
        }
    }

    pub fn key(&self) -> &Entity<InputState> {
        &self.key
    }

    pub fn error(&self) -> Option<SharedString> {
        self.error.clone()
    }

    pub fn notice(&self) -> Option<SharedString> {
        self.notice.as_ref().map(|(notice, _)| notice.clone())
    }

    pub fn is_working(&self) -> bool {
        self.working.is_some()
    }

    pub fn activate(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let key = self.key.read(cx).value().trim().to_owned();
        if key.is_empty() {
            self.notice = None;
            self.error = Some(t!("settings.general:license.errors.keyRequired"));
            cx.notify();
            return;
        }
        let core = core(cx).clone();
        let activated = cx.background_spawn(async move { license_activate(&core, key).await });
        self.work(
            activated,
            t!("settings.general:license.messages.activated"),
            window,
            cx,
        );
    }

    pub fn clear(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let core = core(cx).clone();
        let cleared = cx.background_spawn(async move { license_clear_local(&core) });
        self.work(
            cleared,
            t!("settings.general:license.messages.removed"),
            window,
            cx,
        );
    }

    fn work(
        &mut self,
        result: Task<Result<LicenseActivateResult, String>>,
        notice: SharedString,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.is_working() {
            return;
        }
        self.error = None;
        self.notice = None;
        self.working = Some(cx.spawn_in(window, async move |activation, cx| {
            let result = result.await;
            let shown = activation.update_in(cx, |activation, window, cx| {
                activation.working = None;
                match result {
                    Ok(result) => {
                        activation
                            .key
                            .update(cx, |key, cx| key.set_value("", window, cx));
                        activation.show_notice(notice, cx);
                        License::set(result.status, cx);
                    }
                    Err(error) => activation.error = Some(error.into()),
                }
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "the license view closed");
            }
        }));
        cx.notify();
    }

    fn show_notice(&mut self, notice: SharedString, cx: &mut Context<Self>) {
        let hide = cx.spawn(async move |activation, cx| {
            cx.background_executor().timer(NOTICE_TIME).await;
            let hidden = activation.update(cx, |activation, cx| {
                activation.notice = None;
                cx.notify();
            });
            if let Err(error) = hidden {
                tracing::debug!(%error, "the license view closed");
            }
        });
        self.notice = Some((notice, hide));
    }
}

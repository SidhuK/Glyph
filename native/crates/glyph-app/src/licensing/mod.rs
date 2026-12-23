mod activation;
mod lock_screen;
mod remaining;
#[cfg(test)]
mod tests;

use glyph_core::api::{LicenseStatus, license_bootstrap_status};
use gpui::{App, AppContext as _, Global, SharedString, Window};

pub use activation::Activation;
pub use lock_screen::LockScreen;
pub use remaining::{is_trial_urgent, trial_remaining};

use crate::{
    app::core,
    commands::{self, Command, register_when},
};

pub const KEY_PLACEHOLDER: &str = "XXXX-XXXX-XXXX-XXXX";

#[derive(Default)]
pub struct License {
    status: Option<LicenseStatus>,
    error: Option<SharedString>,
}

impl Global for License {}

pub fn init(cx: &mut App) {
    cx.set_global(License::default());
    let has_status = |_: &Window, cx: &App| License::get(cx).status.is_some();
    register_when(Command::BuyGlyphLicense, cx, has_status, |_, cx| {
        License::buy(cx);
    });
}

impl License {
    pub fn get(cx: &App) -> &Self {
        cx.global::<Self>()
    }

    pub fn status(cx: &App) -> Option<&LicenseStatus> {
        Self::get(cx).status.as_ref()
    }

    pub fn error(&self) -> Option<SharedString> {
        self.error.clone()
    }

    pub fn is_loading(&self) -> bool {
        self.status.is_none() && self.error.is_none()
    }

    pub fn is_locked(&self) -> bool {
        match &self.status {
            Some(status) => !status.can_use_app,
            None => self.error.is_some(),
        }
    }

    pub fn refresh(cx: &mut App) {
        let core = core(cx).clone();
        let status = cx.background_spawn(async move { license_bootstrap_status(&core) });
        cx.spawn(async move |cx| {
            let status = status.await;
            cx.update(|cx| match status {
                Ok(status) => Self::set(status, cx),
                Err(error) => {
                    tracing::error!(%error, "could not read the license");
                    cx.global_mut::<Self>().error = Some(error.into());
                    Self::changed(cx);
                }
            });
        })
        .detach();
    }

    pub fn set(status: LicenseStatus, cx: &mut App) {
        cx.set_global(Self {
            status: Some(status),
            error: None,
        });
        Self::changed(cx);
    }

    fn changed(cx: &mut App) {
        let is_locked = Self::get(cx).is_locked();
        commands::set_locked(is_locked, cx);
        cx.refresh_windows();
    }

    pub fn buy(cx: &App) {
        if let Some(status) = Self::status(cx) {
            cx.open_url(&status.purchase_url);
        }
    }

    pub fn open_support(cx: &App) {
        if let Some(status) = Self::status(cx) {
            cx.open_url(&status.support_url);
        }
    }
}

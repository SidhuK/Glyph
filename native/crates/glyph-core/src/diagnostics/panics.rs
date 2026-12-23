use std::panic::PanicHookInfo;
use std::sync::{Arc, PoisonError, RwLock, TryLockError};

use super::contained::{contained, ends_the_app};

type Rescue = Arc<dyn Fn() + Send + Sync>;

static RESCUE: RwLock<Option<Rescue>> = RwLock::new(None);

pub fn rescue_with(rescue: impl Fn() + Send + Sync + 'static) {
    let mut held = RESCUE.write().unwrap_or_else(PoisonError::into_inner);
    *held = Some(Arc::new(rescue));
}

pub fn guarded<T>(what: &str, work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    contained(work).unwrap_or_else(|panicked| {
        tracing::error!(what, "stopped by a panic, and the app goes on");
        Err(panicked.into())
    })
}

fn rescue() {
    let held = match RESCUE.try_read() {
        Ok(held) => held.clone(),
        Err(TryLockError::Poisoned(held)) => held.into_inner().clone(),
        Err(TryLockError::WouldBlock) => None,
    };
    if let Some(rescue) = held {
        rescue();
    }
}

fn report(info: &PanicHookInfo<'_>) {
    let thread = std::thread::current();
    let thread_name = thread.name().unwrap_or("unnamed");
    let location = info
        .location()
        .map(|location| format!("{}:{}", location.file(), location.line()))
        .unwrap_or_else(|| "unknown location".to_string());
    let payload = info.payload();
    let message = payload
        .downcast_ref::<&str>()
        .map(|message| (*message).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "non-string panic payload".to_string());
    tracing::error!("panic on thread '{thread_name}' at {location}: {message}");
}

pub(super) fn install_hook() {
    let previous = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        if ends_the_app() {
            rescue();
        }
        report(info);
        previous(info);
    }));
}

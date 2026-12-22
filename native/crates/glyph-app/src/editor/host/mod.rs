mod disk;
#[cfg(test)]
pub mod memory;
mod types;

use std::sync::Arc;

use futures::channel::mpsc::UnboundedReceiver;
use gpui::SharedString;

pub use disk::DiskHost;
pub use types::{HostEvent, HostResult, StoredText, Version, WriteOutcome};

pub type SharedHost = Arc<dyn DocumentHost>;

pub trait DocumentHost: Send + Sync + 'static {
    fn id(&self) -> SharedString;

    fn read(&self) -> HostResult<StoredText>;

    fn write(&self, text: &str, expected: Option<Version>) -> HostResult<WriteOutcome>;

    fn keep_copy(&self, text: &str) -> HostResult<String>;

    fn events(&self) -> Option<UnboundedReceiver<HostEvent>> {
        None
    }
}

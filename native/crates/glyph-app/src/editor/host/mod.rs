mod core;
mod disk;
mod fixed;
#[cfg(test)]
pub mod memory;
mod types;

use std::sync::Arc;

use futures::stream::BoxStream;
use gpui::SharedString;

use super::space::NoteSpace;

pub use core::CoreHost;
pub use disk::{DiskHost, is_read_only};
pub use fixed::TextHost;
pub use types::{HostEvent, HostResult, StoredText, Version, WriteOutcome};

pub type HostEvents = BoxStream<'static, HostEvent>;

pub type SharedHost = Arc<dyn DocumentHost>;

pub trait DocumentHost: Send + Sync + 'static {
    fn id(&self) -> SharedString;

    fn read(&self) -> HostResult<StoredText>;

    fn write(&self, text: &str, expected: Option<Version>) -> HostResult<WriteOutcome>;

    fn is_gone(&self) -> bool {
        false
    }

    fn write_again(&self, text: &str) -> HostResult<WriteOutcome> {
        self.write(text, None)
    }

    fn on_disk(&self) -> Option<SharedHost> {
        None
    }

    fn keep_copy(&self, text: &str) -> HostResult<String>;

    fn picture(&self, source: &str) -> HostResult<Vec<u8>> {
        Err(format!("{source} was not found"))
    }

    fn events(&self) -> Option<HostEvents> {
        None
    }

    fn space(&self) -> Option<&NoteSpace> {
        None
    }
}

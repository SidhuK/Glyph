mod archive;
pub mod install;
mod manifest;
pub mod service;
mod signature;
mod source;
#[cfg(test)]
mod tests;

pub use install::update_install;
pub use service::{update_check, update_download_ready, update_ready, UPDATE_CHECK_INTERVAL};
pub use source::UpdateSource;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AvailableUpdate {
    pub current_version: String,
    pub version: String,
    pub notes: Option<String>,
    pub published_at: Option<String>,
    pub(crate) url: String,
    pub(crate) signature: String,
}

#[derive(Debug)]
pub struct ReadyUpdate {
    pub update: AvailableUpdate,
    pub(crate) archive: Vec<u8>,
}

use std::path::Path;

use super::export::{self, BundleInfo};
use crate::space_fs::read_write::paths::reveal_file_manager_path;
use crate::Core;

pub fn diagnostics_sync_logging(core: &Core) -> Result<bool, String> {
    super::sync_logging(core)
}

pub fn diagnostics_clear_logs() -> Result<(), String> {
    super::clear_logs()
}

pub fn diagnostics_default_file_name() -> String {
    export::default_file_name()
}

pub fn diagnostics_export_logs(core: &Core, destination: &Path) -> Result<(), String> {
    let mut destination = destination.to_path_buf();
    let has_zip_extension = destination
        .extension()
        .and_then(|extension| extension.to_str())
        .is_some_and(|extension| extension.eq_ignore_ascii_case("zip"));
    if !has_zip_extension {
        destination.set_extension("zip");
    }
    let is_alpha = core
        .settings()
        .get("updates.releaseChannel")
        .is_some_and(|value| value.as_str() == Some("alpha"));
    let info = BundleInfo {
        app_version: core.info().version.clone(),
        release_channel: if is_alpha { "alpha" } else { "stable" }.to_string(),
    };
    export::write_bundle(&info, &destination)?;
    reveal_file_manager_path(&destination)
}

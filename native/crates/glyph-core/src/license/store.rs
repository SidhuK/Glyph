use crate::{private_file, Core};
use std::path::{Path, PathBuf};

use super::types::LicenseRecord;

const LICENSE_STORE_FILE: &str = "license.json";

pub fn license_path(core: &Core) -> Result<PathBuf, String> {
    let dir = core.config_dir();
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    Ok(dir.join(LICENSE_STORE_FILE))
}

pub fn read_record(path: &Path) -> Result<LicenseRecord, String> {
    private_file::read(path)
}

pub fn write_record(path: &Path, record: &LicenseRecord) -> Result<(), String> {
    private_file::write(path, record)
}

use std::path::{Path, PathBuf};

const REPOSITORY_ROOT: &str = "../../..";

pub struct Sources {
    pub assets: PathBuf,
    pub locales: PathBuf,
    pub command_manifest: PathBuf,
}

impl Sources {
    pub fn new(crate_dir: &Path) -> Self {
        let web = crate_dir.join(REPOSITORY_ROOT).join("src");
        Self {
            assets: crate_dir.join("assets"),
            locales: web.join("i18n/locales"),
            command_manifest: web.join("shared/appCommandManifest.json"),
        }
    }

    pub fn all(&self) -> [&Path; 3] {
        [&self.assets, &self.locales, &self.command_manifest]
    }
}

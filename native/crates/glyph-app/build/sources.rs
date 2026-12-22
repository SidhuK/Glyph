use std::path::{Path, PathBuf};

const REPOSITORY_ROOT: &str = "../../..";

pub struct Sources {
    pub assets: PathBuf,
    pub locales: [PathBuf; 2],
    pub command_manifest: PathBuf,
}

impl Sources {
    pub fn new(crate_dir: &Path) -> Self {
        let web = crate_dir.join(REPOSITORY_ROOT).join("src");
        Self {
            assets: crate_dir.join("assets"),
            locales: [web.join("i18n/locales"), crate_dir.join("locales")],
            command_manifest: web.join("shared/appCommandManifest.json"),
        }
    }

    pub fn all(&self) -> [&Path; 4] {
        let [shared, native] = &self.locales;
        [&self.assets, shared, native, &self.command_manifest]
    }
}

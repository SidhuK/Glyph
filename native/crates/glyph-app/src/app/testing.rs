use std::{
    path::{Path, PathBuf},
    sync::LazyLock,
};

use glyph_core::{
    AppInfo, Core, CoreConfig,
    api::{AppSettings, UpdateSource, space_close},
    index::paths::init_index_root,
    settings::SettingsScope,
    windows::MAIN_WINDOW_LABEL,
};
use gpui::TestAppContext;
use tempfile::TempDir;

use super::Preferences;

const WELCOMED: &str = ".glyph/Glyph/onboarding-note-v2.json";

static INDEX_FOLDER: LazyLock<TempDir> = LazyLock::new(|| tempfile::tempdir().unwrap());

pub struct TestApp {
    pub core: Core,
    folder: TempDir,
}

impl TestApp {
    pub fn start(cx: &mut TestAppContext) -> Self {
        Self::start_with_updates(None, cx)
    }

    pub fn start_with_updates(updates: Option<UpdateSource>, cx: &mut TestAppContext) -> Self {
        init_index_root(INDEX_FOLDER.path()).unwrap();
        let folder = tempfile::tempdir().unwrap();
        let info = AppInfo {
            name: "Glyph".into(),
            version: "0.0.0".into(),
            identifier: "com.example.glyph".into(),
        };
        let mut config = CoreConfig::in_dir(info, folder.path());
        config.update_source = updates;
        let core = Core::new(config).unwrap();
        let settings: AppSettings = glyph_core::api::settings_load(&core, &SettingsScope::Global);
        let preferences = Preferences::new(settings, &Default::default());
        cx.update(|cx| super::init(core.clone(), preferences, cx))
            .unwrap();
        cx.update(|cx| cx.set_reduce_motion(true));
        cx.executor().allow_parking();
        cx.run_until_parked();
        Self { core, folder }
    }

    pub fn space(&self, files: &[(&str, &str)]) -> PathBuf {
        let space = self.folder.path().join("space");
        std::fs::create_dir_all(&space).unwrap();
        let space = space.canonicalize().unwrap();
        write(&space.join(WELCOMED), "");
        for (path, text) in files {
            write(&space.join(path), text);
        }
        space
    }
}

impl Drop for TestApp {
    fn drop(&mut self) {
        if let Err(error) = space_close(&self.core, MAIN_WINDOW_LABEL) {
            eprintln!("the test space stayed open: {error}");
        }
    }
}

pub fn write(path: &Path, text: &str) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    std::fs::write(path, text).unwrap();
}

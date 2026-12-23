use std::ops::Deref;
use std::path::{Path, PathBuf};
use std::sync::MutexGuard;

use crate::index::paths::{init_test_index_root, test_index_root_lock};
use crate::{AppInfo, Core, CoreConfig};

pub fn wait_for_temporary_file(folder: &Path) {
    let is_writing = || {
        let entries = std::fs::read_dir(folder).expect("folder is readable");
        entries
            .flatten()
            .any(|entry| entry.file_name().to_string_lossy().contains(".tmp."))
    };
    while !is_writing() {
        std::hint::spin_loop();
    }
}

pub struct TestCore {
    core: Core,
    pub dir: PathBuf,
    _index_root: MutexGuard<'static, ()>,
}

impl TestCore {
    pub fn new() -> Self {
        let dir = std::env::temp_dir().join(format!("glyph-core-{}", uuid::Uuid::new_v4()));
        let index_root = test_index_root_lock();
        init_test_index_root(dir.join("index"));
        let info = AppInfo {
            name: "Glyph".to_string(),
            version: "0.0.0".to_string(),
            identifier: "com.example.glyph".to_string(),
        };
        let core = Core::new(CoreConfig::in_dir(info, &dir)).expect("core starts");
        Self {
            core,
            dir,
            _index_root: index_root,
        }
    }

    pub fn store(&self, key: &str, value: serde_json::Value) {
        self.settings()
            .update(|entries| {
                entries.insert(key.to_string(), value);
                Ok(())
            })
            .expect("setting is stored");
    }

    pub fn open_space(&self, window: &str) -> PathBuf {
        let root = self.dir.join("space");
        crate::api::space_create(self, window, root.to_string_lossy().into_owned())
            .expect("space opens");
        self.space().root_for_window(window).expect("space is open")
    }
}

impl Deref for TestCore {
    type Target = Core;

    fn deref(&self) -> &Core {
        &self.core
    }
}

impl Drop for TestCore {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

use std::collections::BTreeMap;

use crate::file_tree::normalize_entries;
use crate::file_tree_appearance::commands::file_tree_appearance_list;
use crate::file_tree_appearance::types::FileTreeAppearance;
use crate::pinned_files::commands::pinned_files_list;
use crate::settings::{
    people_mentions_as_tags_sync, registered_space_set_current, settings_load,
    settings_load_for_window, AppSettings, SettingsScope,
};
use crate::space::commands::{space_create, space_get_current_info, space_open};
use crate::space::helpers::SpaceInfo;
use crate::space_fs::list::space_list_dir;
use crate::space_fs::types::FsEntry;
use crate::workspace::{restorable_workspace_session, RestorableSession};
use crate::Core;

#[derive(Clone, Debug, Default)]
pub struct InitialFileTree {
    pub root_entries: Vec<FsEntry>,
    pub item_appearance: BTreeMap<String, FileTreeAppearance>,
    pub pinned_files: Vec<String>,
}

#[derive(Clone, Debug)]
pub struct OpenedSpace {
    pub info: SpaceInfo,
    pub file_tree: Result<InitialFileTree, String>,
    pub session: Result<Option<RestorableSession>, String>,
}

#[derive(Clone, Debug)]
pub struct InitialSpace {
    pub settings: AppSettings,
    pub space: Result<Option<OpenedSpace>, String>,
}

fn load_file_tree(core: &Core, window: &str) -> Result<InitialFileTree, String> {
    Ok(InitialFileTree {
        root_entries: normalize_entries(space_list_dir(core, window, None, None, None, None)?),
        item_appearance: file_tree_appearance_list(core, window)?,
        pinned_files: pinned_files_list(core, window)?,
    })
}

fn open_saved_space(core: &Core, window: &str) -> Result<Option<SpaceInfo>, String> {
    if let Some(info) = space_get_current_info(core, window)? {
        return Ok(Some(info));
    }
    let settings = settings_load(core, &SettingsScope::Global);
    settings
        .current_space_path
        .filter(|path| settings.recent_spaces.contains(path))
        .map(|path| space_open(core, window, path))
        .transpose()
}

fn opened_space(core: &Core, window: &str, info: SpaceInfo, settings: &AppSettings) -> OpenedSpace {
    OpenedSpace {
        file_tree: load_file_tree(core, window),
        session: if info.welcome_note_path.is_some() {
            Ok(None)
        } else {
            restorable_workspace_session(core, window, &info.root, settings.ui.resume_last_session)
        },
        info,
    }
}

pub fn initial_space_resolve(core: &Core, window: &str) -> InitialSpace {
    people_mentions_as_tags_sync(core);
    let opened = open_saved_space(core, window);
    let settings = settings_load_for_window(core, window);
    let space = opened.map(|info| info.map(|info| opened_space(core, window, info, &settings)));
    InitialSpace { settings, space }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SpaceEntry {
    Open,
    Create,
}

#[derive(Clone, Debug)]
pub struct EnteredSpace {
    pub settings: AppSettings,
    pub space: OpenedSpace,
}

pub fn space_enter(
    core: &Core,
    window: &str,
    path: &str,
    entry: SpaceEntry,
) -> Result<EnteredSpace, String> {
    let info = match entry {
        SpaceEntry::Open => space_open(core, window, path.to_string())?,
        SpaceEntry::Create => space_create(core, window, path.to_string())?,
    };
    registered_space_set_current(core, &info.root)?;
    let settings = settings_load_for_window(core, window);
    let space = opened_space(core, window, info, &settings);
    Ok(EnteredSpace { settings, space })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::index::people_mentions_as_tags_test_lock;
    use crate::settings::registered_spaces_list;
    use crate::test_support::TestCore;

    #[test]
    fn starts_without_a_space_until_one_is_registered() {
        let _lock = people_mentions_as_tags_test_lock();
        let core = TestCore::new();
        assert!(matches!(
            initial_space_resolve(&core, "main").space,
            Ok(None)
        ));
    }

    #[test]
    fn opens_the_saved_space_in_a_new_window() {
        let _lock = people_mentions_as_tags_test_lock();
        let core = TestCore::new();
        let root = core.open_space("first").to_string_lossy().to_string();
        registered_space_set_current(&core, &root).unwrap();
        let opened = initial_space_resolve(&core, "second")
            .space
            .unwrap()
            .unwrap();
        assert_eq!(opened.info.root, root);
        assert!(opened.file_tree.is_ok());
        assert_eq!(opened.session, Ok(None));
    }

    #[test]
    fn reports_a_saved_space_that_cannot_open() {
        let _lock = people_mentions_as_tags_test_lock();
        let core = TestCore::new();
        registered_space_set_current(&core, "/missing/space").unwrap();
        assert!(initial_space_resolve(&core, "main").space.is_err());
    }

    #[test]
    fn entering_a_space_registers_it_as_the_current_one() {
        let _lock = people_mentions_as_tags_test_lock();
        let core = TestCore::new();
        let path = core.dir.join("fresh").to_string_lossy().to_string();
        let entered = space_enter(&core, "main", &path, SpaceEntry::Create).unwrap();
        let root = entered.space.info.root;
        assert_eq!(registered_spaces_list(&core), std::slice::from_ref(&root));
        assert_eq!(entered.settings.current_space_path, Some(root));
        assert!(space_enter(&core, "main", "/missing/space", SpaceEntry::Open).is_err());
    }
}

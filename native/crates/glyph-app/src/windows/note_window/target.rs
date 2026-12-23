use std::path::{Path, PathBuf};

use glyph_core::{
    Core,
    api::{
        external_markdown_path_in_space, external_markdown_window_label, space_get_current,
        space_relativize_path,
    },
    rel_path::{display_name_from_path, is_same_or_inside},
    windows::MAIN_WINDOW_LABEL,
};
use gpui::SharedString;

use crate::editor::{CoreHost, DiskHost, NoteSpace, SharedHost, is_read_only};

const FOLDER_SEPARATOR: &str = " / ";
const SHOWN_FOLDERS: usize = 2;

#[derive(Clone)]
pub struct NoteTarget {
    pub label: SharedString,
    pub path: PathBuf,
    pub inside: Option<NoteSpace>,
    pub is_read_only: bool,
}

fn inside_space(core: &Core, label: &str, path: &Path) -> Option<NoteSpace> {
    let absolute = path.to_string_lossy().into_owned();
    let relative = space_relativize_path(core, label, absolute).ok()?;
    let root = space_get_current(core, label)?;
    Some(NoteSpace::new(
        core.clone(),
        MAIN_WINDOW_LABEL,
        PathBuf::from(root),
        relative,
    ))
}

impl NoteTarget {
    pub fn in_space(core: &Core, window: &str, path: &str) -> Result<Self, String> {
        Self::outside(core, external_markdown_path_in_space(core, window, path)?)
    }

    pub fn outside(core: &Core, path: PathBuf) -> Result<Self, String> {
        let label = external_markdown_window_label(&path)?;
        let file = path.metadata().map_err(|error| error.to_string())?;
        Ok(Self {
            inside: inside_space(core, &label, &path),
            is_read_only: is_read_only(&file),
            label: label.into(),
            path,
        })
    }

    pub fn host(&self) -> SharedHost {
        match &self.inside {
            Some(space) => std::sync::Arc::new(CoreHost::new(space.clone())),
            None => std::sync::Arc::new(DiskHost::new(self.path.clone())),
        }
    }

    pub fn title(&self) -> SharedString {
        let name = self.path.file_name().unwrap_or_default().to_string_lossy();
        display_name_from_path(&name).to_owned().into()
    }

    pub fn window_title(&self) -> SharedString {
        format!("{} - Glyph", self.title()).into()
    }

    pub fn folder(&self) -> SharedString {
        let written = match &self.inside {
            Some(space) => PathBuf::from(space.path()),
            None => self.path.clone(),
        };
        let folders: Vec<_> = written
            .parent()
            .into_iter()
            .flat_map(Path::components)
            .filter_map(|part| match part {
                std::path::Component::Normal(name) => Some(name.to_string_lossy()),
                _ => None,
            })
            .collect();
        let skipped = match self.inside {
            Some(_) => 0,
            None => folders.len().saturating_sub(SHOWN_FOLDERS),
        };
        folders[skipped..].join(FOLDER_SEPARATOR).into()
    }

    pub fn path_after(&self, from: &str, to: &str, is_folder: bool) -> Option<String> {
        let path = self.inside.as_ref().filter(|space| space.is_open())?.path();
        let is_moved = path == from || (is_folder && is_same_or_inside(path, from));
        is_moved.then(|| format!("{to}{}", &path[from.len()..]))
    }
}

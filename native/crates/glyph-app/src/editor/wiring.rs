use std::path::PathBuf;

use glyph_core::{
    Core, CoreConfig,
    api::{settings_load_for_window, space_open},
    app_core::AppInfo,
    windows::MAIN_WINDOW_LABEL,
};
use gpui::{App, Global};

use super::{NoteSpace, settings::ActiveSettings};
use crate::app::AppPaths;

struct OwnCore {
    core: Core,
    root: PathBuf,
}

impl Global for OwnCore {}

fn info() -> AppInfo {
    AppInfo {
        name: "Glyph".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        identifier: "com.karatsidhu.glyph.dev".into(),
    }
}

fn start(root: &str, cx: &App) -> Result<OwnCore, String> {
    let home = cx
        .try_global::<AppPaths>()
        .and_then(|paths| paths.home.clone());
    let config = match home {
        Some(home) => CoreConfig::in_dir(info(), &home.join("core")),
        None => CoreConfig::for_app(info())?,
    };
    let core = Core::new(config)?;
    let space = space_open(&core, MAIN_WINDOW_LABEL, root.to_owned())?;
    Ok(OwnCore {
        core,
        root: PathBuf::from(space.root),
    })
}

pub fn space_for(root: &str, path: &str, cx: &mut App) -> Result<NoteSpace, String> {
    if cx.try_global::<OwnCore>().is_none() {
        let own = start(root, cx)?;
        cx.set_global(own);
    }
    let own = cx.global::<OwnCore>();
    let (core, root) = (own.core.clone(), own.root.clone());
    ActiveSettings::follow(
        &settings_load_for_window(&core, MAIN_WINDOW_LABEL).editor,
        cx,
    );
    Ok(NoteSpace::new(
        core,
        MAIN_WINDOW_LABEL,
        root,
        path.to_owned(),
    ))
}

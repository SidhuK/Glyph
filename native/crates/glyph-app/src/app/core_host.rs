use std::path::Path;

use glyph_core::{AppInfo, Core, CoreConfig, diagnostics};
use gpui::{App, Global};

use super::{core_events, save_requests};
use crate::commands::APP_NAME;

const IDENTIFIER: &str = if cfg!(debug_assertions) {
    "com.karatsidhu.glyph.dev"
} else {
    "com.karatsidhu.glyph"
};

struct Host(Core);

impl Global for Host {}

pub(super) fn config(home: Option<&Path>) -> Result<CoreConfig, String> {
    let info = AppInfo {
        name: APP_NAME.into(),
        version: env!("CARGO_PKG_VERSION").into(),
        identifier: IDENTIFIER.into(),
    };
    let Some(home) = home else {
        return CoreConfig::for_app(info);
    };
    let (config, data, logs) = if cfg!(target_os = "macos") {
        let support = home.join("Library/Application Support");
        (support.clone(), support, home.join("Library/Logs"))
    } else {
        let data = home.join(".local/share");
        (home.join(".config"), data.clone(), data)
    };
    let logs = logs.join(IDENTIFIER);
    Ok(CoreConfig {
        info,
        config_dir: config.join(IDENTIFIER),
        data_dir: data.join(IDENTIFIER),
        log_dir: if cfg!(target_os = "macos") {
            logs
        } else {
            logs.join("logs")
        },
        update_source: None,
    })
}

pub(super) fn start(home: Option<&Path>) -> Result<Core, String> {
    let core = Core::new(config(home)?)?;
    diagnostics::init_tracing();
    diagnostics::init(&core)?;
    Ok(core)
}

pub(super) fn init(core: Core, cx: &mut App) {
    core_events::init(&core, cx);
    save_requests::init(&core, cx);
    cx.set_global(Host(core));
}

pub fn core(cx: &App) -> &Core {
    &cx.global::<Host>().0
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn another_home_keeps_every_file_inside_it() {
        let home = Path::new("/tmp/another-home");
        let config = config(Some(home)).unwrap();
        for folder in [&config.config_dir, &config.data_dir, &config.log_dir] {
            assert!(folder.starts_with(home), "{}", folder.display());
        }
        assert!(config.config_dir.ends_with(IDENTIFIER));
    }
}

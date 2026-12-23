mod app_icon;
mod core_events;
mod core_host;
mod day;
mod geometry;
mod interface;
mod minute;
mod preferences;
mod quit;
mod save_setting;
mod saves;
mod settings;
#[cfg(test)]
pub(crate) mod testing;

use anyhow::{Result, anyhow};
use glyph_core::{Core, api::settings_load, settings::SettingsScope};
use gpui::{
    App, AppContext as _, Entity, Render, Window, WindowBackgroundAppearance, WindowOptions,
};
use gpui_base::Root;

pub use app_icon::icon_picture;
pub use core_events::{CoreEvents, core_events};
pub use core_host::core;
pub use day::{Day, day};
pub use geometry::{follow_geometry, saved_bounds};
pub use interface::update_interface_state;
pub use minute::minute;
pub use preferences::Preferences;
pub use quit::{SAVE_FAILED, close_window, quit, save_then};
pub use save_setting::save_setting;
pub use saves::{SaveRegistration, Saves, saves_in};
pub(crate) use settings::show_recent_spaces;
pub use settings::{apply_settings, settings};

use crate::{
    areas, assets, commands, gallery,
    harness::Arguments,
    i18n,
    licensing::{self, License},
    shell,
    theme::Theme,
    ui, updates,
};

pub fn init(core: Core, preferences: Preferences, cx: &mut App) -> Result<()> {
    assets::load_fonts(cx)?;
    gpui_component::init(cx);
    i18n::set_language(preferences.language, cx);
    Theme::init(preferences.appearance, cx);
    commands::init(preferences.shortcuts, cx);
    ui::init(cx);
    core_host::init(core, cx);
    settings::init(preferences.settings, cx);
    shell::init(preferences.shell, cx);
    licensing::init(cx);
    updates::init(cx);
    saves::init(cx);
    day::init(cx);
    minute::init(cx);
    quit::init(cx);
    areas::init(cx);
    Ok(())
}

pub fn change_language(language: i18n::Language, cx: &mut App) {
    i18n::set_language(language, cx);
    commands::language_changed(cx);
    cx.refresh_windows();
}

pub fn open_window<V: Render>(
    options: WindowOptions,
    cx: &mut App,
    build: impl FnOnce(&mut Window, &mut App) -> Entity<V> + 'static,
) {
    let window = cx.open_window(options, move |window, cx| {
        let view = build(window, cx);
        cx.new(|cx| Root::new(view, window, cx))
    });
    cx.spawn(async move |_| {
        if let Err(error) = window.await {
            tracing::error!(%error, "could not open a window");
        }
    })
    .detach();
}

pub fn start(arguments: Arguments, cx: &mut App) -> Result<()> {
    let core = core_host::start(arguments.home.as_deref()).map_err(|error| anyhow!(error))?;
    let settings = settings_load(&core, &SettingsScope::Global);
    let interface = interface::load(&core);
    init(core, Preferences::new(settings, &interface), cx)?;
    interface::apply(interface, cx);
    app_icon::show(self::settings(cx).ui.app_icon);
    License::refresh(cx);
    #[cfg(debug_assertions)]
    if arguments.sample_areas {
        crate::harness::register_sample_areas(cx);
    }
    #[cfg(debug_assertions)]
    if let Some(path) = &arguments.command_socket {
        crate::harness::listen(path, cx)?;
    }
    if arguments.gallery {
        gallery::open(cx);
    } else {
        shell::open_main_window(arguments.space, cx);
    }
    cx.activate(true);
    Ok(())
}

pub fn window_background(cx: &App) -> WindowBackgroundAppearance {
    use crate::theme::ActiveTheme as _;
    if cx.theme().settings.translucent {
        WindowBackgroundAppearance::Blurred
    } else {
        WindowBackgroundAppearance::Opaque
    }
}

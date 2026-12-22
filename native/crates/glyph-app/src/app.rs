use std::path::PathBuf;

use anyhow::Result;
use gpui::{
    App, AppContext as _, Entity, Render, Window, WindowBackgroundAppearance, WindowOptions,
};
use gpui_base::Root;

use crate::{
    areas, assets, commands, gallery,
    harness::Arguments,
    i18n::{self, Language},
    shell::{self, ShellSettings},
    theme::{AppearanceSettings, Theme},
    ui,
};

pub struct AppPaths {
    pub home: Option<PathBuf>,
}

impl gpui::Global for AppPaths {}

pub struct Preferences {
    pub appearance: AppearanceSettings,
    pub language: Language,
    pub shortcuts: commands::ShortcutOverrides,
    pub shell: ShellSettings,
}

impl Default for Preferences {
    fn default() -> Self {
        Self {
            appearance: AppearanceSettings::default(),
            language: i18n::detect_system_language(),
            shortcuts: commands::ShortcutOverrides::default(),
            shell: ShellSettings::default(),
        }
    }
}

pub fn init(preferences: Preferences, cx: &mut App) -> Result<()> {
    assets::load_fonts(cx)?;
    gpui_component::init(cx);
    i18n::set_language(preferences.language, cx);
    Theme::init(preferences.appearance, cx);
    commands::init(preferences.shortcuts, cx);
    ui::init(cx);
    shell::init(preferences.shell, cx);
    areas::init(cx);
    Ok(())
}

pub fn change_language(language: Language, cx: &mut App) {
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
    cx.set_global(AppPaths {
        home: arguments.home,
    });
    init(Preferences::default(), cx)?;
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

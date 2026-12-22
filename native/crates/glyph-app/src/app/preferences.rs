use glyph_core::{
    api::{AppSettings, InterfaceState},
    settings::WindowFrame,
    shortcuts::Shortcut as StoredShortcut,
};
use gpui::px;

use crate::{
    commands::{Command, Shortcut, ShortcutOverrides, normalize_key},
    i18n::Language,
    shell::{EnabledPeriods, LayoutSettings, ShellSettings},
    theme::{
        AppearanceSettings, CornerStyle, CustomTheme, HeadingPalette, ThemeMode, WindowFrameStyle,
    },
};

pub struct Preferences {
    pub settings: AppSettings,
    pub appearance: AppearanceSettings,
    pub language: Language,
    pub shortcuts: ShortcutOverrides,
    pub shell: ShellSettings,
}

impl Preferences {
    pub fn new(settings: AppSettings, interface: &InterfaceState) -> Self {
        let mut layout = LayoutSettings {
            list_width: px(settings.ui.folio_notes_width as f32),
            ..LayoutSettings::default()
        };
        if let Some(widths) = interface.panel_widths {
            layout.sidebar_width = px(widths.sidebar as f32);
            layout.panel_width = px(widths.right_panel as f32);
        }
        Self::with_layout(settings, layout)
    }

    pub(super) fn with_layout(settings: AppSettings, layout: LayoutSettings) -> Self {
        Self {
            appearance: appearance(&settings),
            language: Language::from_id(settings.ui.language.as_str()).unwrap_or_default(),
            shortcuts: shortcuts(&settings),
            shell: shell(&settings, layout),
            settings,
        }
    }
}

fn appearance(settings: &AppSettings) -> AppearanceSettings {
    let ui = &settings.ui;
    let custom_themes = ui.custom_themes.iter().filter_map(|theme| {
        serde_json::to_value(theme)
            .map_err(|error| error.to_string())
            .and_then(|json| CustomTheme::parse(&json).map_err(|error| format!("{error:?}")))
            .inspect_err(|error| tracing::warn!(%error, name = theme.name, "unusable theme"))
            .ok()
    });
    AppearanceSettings {
        mode: ThemeMode::from_id(ui.theme.as_str()).unwrap_or_default(),
        light_theme: ui.light_theme_id.clone().into(),
        dark_theme: ui.dark_theme_id.clone().into(),
        custom_themes: custom_themes.collect(),
        ui_font: ui.font_family.clone().into(),
        editor_font: ui.editor_font_family.clone().into(),
        heading_font: ui
            .heading_font_enabled
            .then(|| ui.heading_font_family.clone().into()),
        mono_font: ui.mono_font_family.clone().into(),
        ui_font_size: ui.font_size as f32,
        editor_font_size: ui.editor_font_size as f32,
        corners: CornerStyle::from_id(ui.corner_radius_style.as_str()).unwrap_or_default(),
        window_frame: match ui.window_frame {
            WindowFrame::Frame => WindowFrameStyle::Framed,
            WindowFrame::Frameless => WindowFrameStyle::Frameless,
        },
        translucent: ui.translucent_app,
        heading_palette: HeadingPalette::from_id(settings.editor.heading_palette_id.as_str())
            .unwrap_or_default(),
    }
}

fn shortcut(stored: &StoredShortcut) -> Shortcut {
    Shortcut {
        meta: stored.meta,
        ctrl: stored.ctrl,
        alt: stored.alt,
        shift: stored.shift,
        key: normalize_key(&stored.key).into(),
    }
}

fn shortcuts(settings: &AppSettings) -> ShortcutOverrides {
    let bindings = settings.shortcuts.iter();
    bindings
        .filter_map(|(id, stored)| Some((Command::from_id(id)?, stored.as_ref().map(shortcut))))
        .collect()
}

fn shell(settings: &AppSettings, layout: LayoutSettings) -> ShellSettings {
    let ui = &settings.ui;
    let order = ui.sidebar_order.clone();
    let visible = order.iter().copied();
    ShellSettings {
        layout,
        sidebar_visible: visible
            .filter(|item| ui.sidebar_visibility.is_visible(*item))
            .collect(),
        sidebar_order: order,
        periods: EnabledPeriods {
            week: settings.daily_notes.weekly_notes,
            month: settings.daily_notes.monthly_notes,
            quarter: settings.daily_notes.quarterly_notes,
        },
        ai_enabled: ui.ai_enabled,
        archive_enabled: settings.archive.enabled,
        folio: ui.folio_mode,
        zen: settings.editor.zen_mode,
        license: None,
    }
}

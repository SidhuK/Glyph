use std::{cell::Cell, rc::Rc};

use gpui::{
    App, BorrowAppContext as _, Global, Hsla, Pixels, SharedString, Subscription, Window, px,
};

use super::{
    appearance::Appearance,
    builtin::{BuiltinThemes, ThemeDefinition},
    color::fade,
    colors::Colors,
    component_theme,
    scale::{MAX_EDITOR_FONT_SIZE, MIN_EDITOR_FONT_SIZE, Radii, Scale, compact_display_boost},
    settings::{AppearanceSettings, ThemeMode, WindowFrameStyle},
};

const TRANSLUCENT_FRAME_PERCENT: f32 = 42.;

#[derive(Clone, Debug, PartialEq)]
pub struct Fonts {
    pub ui: SharedString,
    pub editor: SharedString,
    pub heading: SharedString,
    pub mono: SharedString,
    pub editor_size: Pixels,
}

#[derive(Clone, Debug)]
pub struct Theme {
    pub id: SharedString,
    pub label: SharedString,
    pub appearance: Appearance,
    pub colors: Colors,
    sidebar_colors: Option<Colors>,
    pub sidebar_label: Hsla,
    pub window_frame_surface: Hsla,
    pub radius: Radii,
    pub scale: Scale,
    pub fonts: Fonts,
    pub settings: AppearanceSettings,
}

struct ActiveThemeState {
    theme: Theme,
    sidebar: Option<Theme>,
    is_sidebar: Rc<Cell<bool>>,
    system: Appearance,
    screen_width: f32,
}

impl Global for ActiveThemeState {}

pub trait ActiveTheme {
    fn theme(&self) -> &Theme;
}

impl ActiveTheme for App {
    fn theme(&self) -> &Theme {
        let state = self.global::<ActiveThemeState>();
        match &state.sidebar {
            Some(sidebar) if state.is_sidebar.get() => sidebar,
            _ => &state.theme,
        }
    }
}

pub(super) fn sidebar_switch(cx: &App) -> Rc<Cell<bool>> {
    cx.global::<ActiveThemeState>().is_sidebar.clone()
}

pub(super) fn own_sidebar(cx: &App) -> Option<&Theme> {
    cx.global::<ActiveThemeState>().sidebar.as_ref()
}

impl Theme {
    pub fn init(settings: AppearanceSettings, cx: &mut App) {
        let system = cx.window_appearance().into();
        let screen_width = cx
            .primary_display()
            .map_or(0., |display| f32::from(display.bounds().size.width));
        let theme = Self::resolve(settings, system, screen_width);
        cx.set_global(ActiveThemeState {
            sidebar: theme.sidebar(),
            theme,
            is_sidebar: Rc::default(),
            system,
            screen_width,
        });
        Self::apply(cx);
    }

    pub fn update_settings(cx: &mut App, change: impl FnOnce(&mut AppearanceSettings)) {
        let mut settings = cx.theme().settings.clone();
        change(&mut settings);
        if settings != cx.theme().settings {
            Self::rebuild(cx, |state| state.theme.settings = settings);
        }
    }

    pub fn observe_in(
        window: &mut Window,
        cx: &mut App,
        changed: impl Fn(&mut Window, &mut App) + 'static,
    ) -> Subscription {
        window.observe_global::<ActiveThemeState>(cx, changed)
    }

    pub fn set_system_appearance(appearance: Appearance, cx: &mut App) {
        if cx.global::<ActiveThemeState>().system != appearance {
            Self::rebuild(cx, |state| state.system = appearance);
        }
    }

    pub fn set_screen_width(width: f32, cx: &mut App) {
        if cx.global::<ActiveThemeState>().screen_width != width {
            Self::rebuild(cx, |state| state.screen_width = width);
        }
    }

    pub fn is_dark(&self) -> bool {
        self.appearance.is_dark()
    }

    pub fn is_framed(&self) -> bool {
        self.settings.window_frame == WindowFrameStyle::Framed
    }

    pub fn sidebar_surface(&self) -> Hsla {
        if self.is_framed() {
            gpui::transparent_black()
        } else if self.settings.translucent {
            fade(self.colors.bg_sidebar, TRANSLUCENT_FRAME_PERCENT)
        } else {
            self.colors.bg_sidebar
        }
    }

    pub fn definitions(&self, appearance: Appearance) -> Vec<ThemeDefinition> {
        let builtin = BuiltinThemes::get().list(appearance).cloned();
        let custom = self.settings.custom_themes.iter();
        builtin
            .chain(custom.map(|theme| theme.definition(appearance)))
            .collect()
    }

    fn sidebar(&self) -> Option<Self> {
        let colors = self.sidebar_colors?;
        Some(Self {
            appearance: Appearance::Dark,
            colors,
            sidebar_label: colors.text_primary.opacity(self.sidebar_label.a),
            ..self.clone()
        })
    }

    fn rebuild(cx: &mut App, change: impl FnOnce(&mut ActiveThemeState)) {
        cx.update_global(|state: &mut ActiveThemeState, _| {
            change(state);
            let settings = state.theme.settings.clone();
            state.theme = Self::resolve(settings, state.system, state.screen_width);
            state.sidebar = state.theme.sidebar();
        });
        Self::apply(cx);
    }

    fn apply(cx: &mut App) {
        let theme = cx.theme().clone();
        component_theme::apply(&theme, cx);
        cx.refresh_windows();
    }

    pub fn resolve(settings: AppearanceSettings, system: Appearance, screen_width: f32) -> Self {
        let appearance = match settings.mode {
            ThemeMode::Light => Appearance::Light,
            ThemeMode::Dark => Appearance::Dark,
            ThemeMode::System => system,
        };
        let definition = definition(&settings, appearance);
        let colors = definition.colors;
        let frame_surface = definition.window_frame_surface.unwrap_or_else(|| {
            if settings.translucent {
                fade(colors.bg_sidebar, TRANSLUCENT_FRAME_PERCENT)
            } else {
                colors.bg_sidebar
            }
        });
        Self {
            id: definition.id,
            label: definition.label,
            appearance,
            colors,
            sidebar_colors: definition.sidebar_colors,
            sidebar_label: colors.text_primary.opacity(definition.sidebar_label_ink),
            window_frame_surface: frame_surface,
            radius: settings.corners.into(),
            scale: Scale::new(settings.ui_font_size, compact_display_boost(screen_width)),
            fonts: fonts(&settings),
            settings,
        }
    }
}

fn definition(settings: &AppearanceSettings, appearance: Appearance) -> ThemeDefinition {
    let id = match appearance {
        Appearance::Light => &settings.light_theme,
        Appearance::Dark => &settings.dark_theme,
    };
    let themes = BuiltinThemes::get();
    let custom = settings.custom_themes.iter();
    let custom = custom.rev().find(|theme| theme.id() == *id);
    custom
        .map(|theme| theme.definition(appearance))
        .or_else(|| themes.find(appearance, id).cloned())
        .unwrap_or_else(|| {
            tracing::warn!(%id, "unknown theme, using the Glyph base colors");
            themes.base(appearance).clone()
        })
}

fn fonts(settings: &AppearanceSettings) -> Fonts {
    let editor = settings.editor_font.clone();
    let size = settings.editor_font_size.round();
    Fonts {
        ui: settings.ui_font.clone(),
        heading: settings.heading_font.clone().unwrap_or(editor.clone()),
        editor,
        mono: settings.mono_font.clone(),
        editor_size: px(size.clamp(MIN_EDITOR_FONT_SIZE, MAX_EDITOR_FONT_SIZE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::theme::{CornerStyle, SidebarPalette};

    #[gpui::test]
    fn switching_settings_updates_both_themes(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            Theme::init(AppearanceSettings::default(), cx);
            assert_eq!(cx.theme().id, "glyph-default");
            Theme::update_settings(cx, |settings| {
                settings.mode = ThemeMode::Dark;
                settings.dark_theme = "nord-dark".into();
                settings.corners = CornerStyle::Sharp;
            });
            let theme = cx.theme().clone();
            assert_eq!(theme.id, "nord-dark");
            assert_eq!(theme.radius.lg, px(0.));
            let component = gpui_component::Theme::global(cx);
            assert!(component.is_dark());
            assert_eq!(component.colors.background, theme.colors.bg_primary);
            assert_eq!(component.radius, px(0.));
        });
    }

    #[gpui::test]
    fn a_dark_sidebar_has_its_own_colors(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            Theme::init(AppearanceSettings::default(), cx);
            Theme::update_settings(cx, |settings| settings.light_theme = "ursa".into());
            let text = cx.theme().colors.text_primary;
            {
                let _palette = SidebarPalette::enter(cx);
                assert!(cx.theme().colors.text_primary.l > 0.8);
            }
            assert_eq!(cx.theme().colors.text_primary, text);
        });
    }

    #[gpui::test]
    fn system_mode_follows_the_system(cx: &mut gpui::TestAppContext) {
        cx.update(|cx| {
            gpui_component::init(cx);
            Theme::init(AppearanceSettings::default(), cx);
            Theme::set_system_appearance(Appearance::Dark, cx);
            assert_eq!(cx.theme().id, "glyph-default-dark");
            Theme::set_system_appearance(Appearance::Light, cx);
            assert_eq!(cx.theme().id, "glyph-default");
        });
    }
}

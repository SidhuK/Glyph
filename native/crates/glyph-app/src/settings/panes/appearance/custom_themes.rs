use glyph_core::{
    Core,
    api::{custom_theme_read, custom_theme_write, settings_load},
    settings::{
        SettingsScope,
        app_settings::{CUSTOM_THEMES, DARK_THEME_ID, LIGHT_THEME_ID},
        setting_write,
    },
    themes::{
        CustomThemeError, DEFAULT_DARK_THEME_ID, DEFAULT_LIGHT_THEME_ID, custom_theme_id,
        custom_theme_template_json, is_reserved_theme_name, parse_custom_theme_json,
    },
};
use gpui::{ClipboardItem, Context, IntoElement, Render, Task, Window, div, prelude::*, px};

use super::text;
use crate::{
    app::core,
    platform::{FilePicker, JSON, Pick},
    settings::{
        pane::Pane,
        parts::{Section, SettingsButton, error_notice, info_hint},
        picking::{home_folder, new_path},
    },
    t,
};

const TEMPLATE_NAME: &str = "glyph-theme.json";

fn error_text(error: CustomThemeError) -> String {
    let key = |name: &str| format!("settings.appearance:customThemes.errors.{name}");
    let text = match error {
        CustomThemeError::NotJson(error) => return error,
        CustomThemeError::NotObject => t!(&key("notObject")),
        CustomThemeError::LegacyVersion => t!(&key("legacyVersion")),
        CustomThemeError::UnsupportedVersion { supported } => {
            t!(&key("unsupportedVersion"), version = supported)
        }
        CustomThemeError::InvalidName { max } => t!(&key("invalidName"), max = max),
        CustomThemeError::MissingGroup { path } => t!(&key("missingGroup"), path = path),
        CustomThemeError::InvalidColor { path } => t!(&key("invalidColor"), path = path),
    };
    text.to_string()
}

fn import_theme(core: &Core, path: String) -> Result<(), String> {
    let theme = parse_custom_theme_json(&custom_theme_read(path)?).map_err(error_text)?;
    let id = custom_theme_id(&theme.name);
    let mut themes = settings_load(core, &SettingsScope::Global).ui.custom_themes;
    let is_taken = themes
        .iter()
        .any(|other| custom_theme_id(&other.name) == id);
    if is_taken || is_reserved_theme_name(&theme.name) {
        let name = theme.name;
        return Err(t!("settings.appearance:customThemes.nameTaken", name = name).to_string());
    }
    themes.push(theme);
    setting_write(core, &CUSTOM_THEMES, &themes)
}

pub(super) fn remove_theme(core: &Core, id: &str) -> Result<(), String> {
    let ui = settings_load(core, &SettingsScope::Global).ui;
    if ui.light_theme_id == id {
        setting_write(core, &LIGHT_THEME_ID, &DEFAULT_LIGHT_THEME_ID.to_owned())?;
    }
    if ui.dark_theme_id == id {
        setting_write(core, &DARK_THEME_ID, &DEFAULT_DARK_THEME_ID.to_owned())?;
    }
    let mut themes = ui.custom_themes;
    themes.retain(|theme| custom_theme_id(&theme.name) != id);
    setting_write(core, &CUSTOM_THEMES, &themes)
}

pub(super) struct CustomThemes {
    pane: Pane,
    error: Option<String>,
    running: Option<Task<()>>,
}

impl CustomThemes {
    pub fn new(pane: Pane) -> Self {
        Self {
            pane,
            error: None,
            running: None,
        }
    }

    fn follow(
        &mut self,
        work: impl Future<Output = Result<(), String>> + 'static,
        cx: &mut Context<Self>,
    ) {
        self.error = None;
        self.running = Some(cx.spawn(async move |themes, cx| {
            let result = work.await;
            let shown = themes.update(cx, |themes, cx| {
                themes.running = None;
                themes.error = result.err();
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "settings closed during a theme file action");
            }
        }));
        cx.notify();
    }

    fn import(&mut self, cx: &mut Context<Self>) {
        let picked = FilePicker {
            prompt: Some(text("customThemes.importDialogTitle")),
            pick: Pick::Files(JSON),
            folder: None,
            multiple: false,
        }
        .open(cx);
        let core = core(cx).clone();
        let background = cx.background_executor().clone();
        let work = async move {
            let Some(path) = picked.await?.into_iter().next() else {
                return Ok(());
            };
            let path = path.to_string_lossy().into_owned();
            background
                .spawn(async move { import_theme(&core, path) })
                .await
        };
        self.follow(work, cx);
    }

    fn copy_template(&mut self, cx: &mut Context<Self>) {
        self.error = match custom_theme_template_json() {
            Ok(json) => {
                cx.write_to_clipboard(ClipboardItem::new_string(json));
                None
            }
            Err(error) => Some(error.to_string()),
        };
        cx.notify();
    }

    fn save_template(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_new_path(&home_folder(), Some(TEMPLATE_NAME));
        let background = cx.background_executor().clone();
        let work = async move {
            let Some(path) = new_path(chosen).await? else {
                return Ok(());
            };
            let json = custom_theme_template_json().map_err(|error| error.to_string())?;
            let path = path.to_string_lossy().into_owned();
            background
                .spawn(async move { custom_theme_write(path, json) })
                .await
        };
        self.follow(work, cx);
    }
}

impl Render for CustomThemes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_running = self.running.is_some();
        let button = |id: &'static str, key: &str, act: fn(&mut Self, &mut Context<Self>)| {
            let themes = cx.entity();
            SettingsButton::new(id, text(key), move |_, cx| {
                themes.update(cx, act);
            })
        };
        let import = button("import-theme", "customThemes.import.action", Self::import);
        let copy = button(
            "copy-theme",
            "customThemes.template.copy",
            Self::copy_template,
        );
        let save = button(
            "save-theme",
            "customThemes.template.save",
            Self::save_template,
        );
        Section::new(text("customThemes.sectionTitle"))
            .description(text("customThemes.sectionDescription"))
            .row(
                self.pane
                    .row(
                        "appearance-custom-themes",
                        text("customThemes.import.label"),
                        cx,
                    )
                    .beside_label(info_hint(
                        "import-theme-info",
                        text("customThemes.import.helpAriaLabel"),
                        text("customThemes.import.description"),
                    ))
                    .control(import.disabled(is_running)),
            )
            .row(
                self.pane
                    .row(
                        "appearance-theme-template",
                        text("customThemes.template.label"),
                        cx,
                    )
                    .help(text("customThemes.template.description"))
                    .control(
                        div()
                            .flex()
                            .gap(px(8.))
                            .child(copy)
                            .child(save.disabled(is_running)),
                    ),
            )
            .maybe_element(self.error.clone().map(|error| error_notice(error, cx)))
    }
}

#[cfg(test)]
mod tests {
    use glyph_core::{AppInfo, CoreConfig};

    use super::*;

    #[test]
    fn importing_rejects_taken_names_and_removal_resets_the_modes() {
        let folder = tempfile::tempdir().unwrap();
        let info = AppInfo {
            name: "Glyph".into(),
            version: "0.0.0".into(),
            identifier: "com.example.glyph".into(),
        };
        let core = Core::new(CoreConfig::in_dir(info, folder.path())).unwrap();
        let ui = || settings_load(&core, &SettingsScope::Global).ui;
        let file = folder.path().join("theme.json");
        let path = file.to_string_lossy().into_owned();
        custom_theme_write(path.clone(), custom_theme_template_json().unwrap()).unwrap();
        import_theme(&core, path.clone()).unwrap();
        assert!(
            import_theme(&core, path.clone())
                .unwrap_err()
                .contains("My Theme")
        );
        let id = custom_theme_id("My Theme");
        setting_write(&core, &DARK_THEME_ID, &id).unwrap();
        assert_eq!(ui().dark_theme_id, id);
        remove_theme(&core, &id).unwrap();
        assert_eq!(ui().dark_theme_id, DEFAULT_DARK_THEME_ID);
        assert!(ui().custom_themes.is_empty());
        std::fs::write(&file, "{\"version\":1}").unwrap();
        let old = import_theme(&core, path).unwrap_err();
        assert_eq!(old, text("customThemes.errors.legacyVersion").to_string());
    }
}

use glyph_core::{
    api::{system_fonts_list, system_monospace_fonts_list},
    settings::app_settings::{
        MAX_EDITOR_FONT_SIZE, MAX_UI_FONT_SIZE, MIN_EDITOR_FONT_SIZE, MIN_UI_FONT_SIZE,
    },
};
use gpui::{AppContext as _, Context, Entity, IntoElement, Render, SharedString, Task, Window};
use serde_json::json;

use crate::{
    settings::{
        pane::{Pane, settings_select},
        parts::{NumberField, Section, SettingsRow},
    },
    t,
    ui::SelectOption,
};

const INTERFACE_FONT: &str = "typography-interface-font";
const MONOSPACE_FONT: &str = "typography-monospace-font";
const EDITOR_FONT: &str = "typography-editor-font";
const HEADING_FONT: &str = "typography-heading-font";
const HEADING_FONT_ENABLED: &str = "typography-heading-font-enabled";
const INTERFACE_SIZE: &str = "typography-ui-font-size";
const EDITOR_SIZE: &str = "typography-editor-font-size";

#[derive(Clone)]
struct Fonts {
    all: Vec<String>,
    monospace: Vec<String>,
}

fn sorted(mut fonts: Vec<String>, bundled: &str) -> Vec<String> {
    fonts.push(bundled.to_owned());
    fonts.retain_mut(|font| {
        *font = font.trim().to_owned();
        !font.is_empty()
    });
    fonts.sort_by_key(|font| font.to_lowercase());
    fonts.dedup();
    fonts
}

impl Default for Fonts {
    fn default() -> Self {
        Self::listed(Vec::new(), Vec::new())
    }
}

impl Fonts {
    fn listed(all: Vec<String>, monospace: Vec<String>) -> Self {
        Self {
            all: sorted(all, "Geist"),
            monospace: sorted(monospace, "JetBrains Mono"),
        }
    }

    fn load() -> Result<Self, String> {
        Ok(Self::listed(
            system_fonts_list()?,
            system_monospace_fonts_list()?,
        ))
    }
}

pub(super) struct Typography {
    pane: Pane,
    fonts: Fonts,
    interface_size: Entity<NumberField>,
    editor_size: Entity<NumberField>,
    _loading: Task<()>,
}

fn size_field(
    pane: &Pane,
    id: &'static str,
    value: u32,
    range: (u32, u32),
    window: &mut Window,
    cx: &mut Context<Typography>,
) -> Entity<NumberField> {
    let pane = pane.clone();
    cx.new(|cx| {
        let save = move |value, cx: &mut gpui::App| pane.write(id, json!(value), cx);
        NumberField::new(value, range, save, window, cx)
    })
}

impl Typography {
    pub fn new(pane: Pane, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (interface, editor) = {
            let ui = &pane.settings(cx).ui;
            (ui.font_size, ui.editor_font_size)
        };
        let interface_range = (MIN_UI_FONT_SIZE, MAX_UI_FONT_SIZE);
        let editor_range = (MIN_EDITOR_FONT_SIZE, MAX_EDITOR_FONT_SIZE);
        let fonts = cx.background_spawn(async { Fonts::load() });
        Self {
            interface_size: size_field(
                &pane,
                INTERFACE_SIZE,
                interface,
                interface_range,
                window,
                cx,
            ),
            editor_size: size_field(&pane, EDITOR_SIZE, editor, editor_range, window, cx),
            pane,
            fonts: Fonts::default(),
            _loading: cx.spawn(async move |typography, cx| {
                let fonts = fonts.await;
                let shown = typography.update(cx, |typography, cx| {
                    match fonts {
                        Ok(fonts) => typography.fonts = fonts,
                        Err(error) => typography
                            .pane
                            .rows
                            .update(cx, |rows, cx| rows.fail(error, cx)),
                    }
                    cx.notify();
                });
                if let Err(error) = shown {
                    tracing::debug!(%error, "settings closed before the fonts were listed");
                }
            }),
        }
    }

    fn font_row(
        &self,
        id: &'static str,
        name: &str,
        fonts: &[String],
        selected: &[&str],
        cx: &Context<Self>,
    ) -> SettingsRow {
        let text =
            |part: &str| -> SharedString { t!(&format!("settings.typography:{name}.{part}")) };
        let value = self.pane.value(id, cx);
        let value = value.as_str().unwrap_or_default().to_owned();
        let mut listed: Vec<String> = Vec::new();
        for font in selected {
            let font = (*font).to_owned();
            if !fonts.contains(&font) && !listed.contains(&font) {
                listed.push(font);
            }
        }
        listed.extend_from_slice(fonts);
        let options = listed
            .into_iter()
            .map(|font| SelectOption::new(font.clone(), font))
            .collect();
        let pane = self.pane.clone();
        let select = settings_select(id, value, options, cx, move |font: String, _, cx| {
            pane.write(id, json!(font), cx);
        });
        self.pane
            .row(id, text("label"), cx)
            .help(text("description"))
            .control(select)
    }

    fn size_row(
        &self,
        id: &'static str,
        name: &str,
        field: &Entity<NumberField>,
        cx: &Context<Self>,
    ) -> SettingsRow {
        let text =
            |part: &str| -> SharedString { t!(&format!("settings.typography:{name}.{part}")) };
        self.pane
            .row(id, text("label"), cx)
            .help(text("description"))
            .control(field.clone())
    }
}

impl Render for Typography {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let ui = self.pane.settings(cx).ui.clone();
        self.interface_size
            .update(cx, |field, cx| field.follow(ui.font_size, window, cx));
        self.editor_size.update(cx, |field, cx| {
            field.follow(ui.editor_font_size, window, cx)
        });
        let used = [
            ui.font_family.as_str(),
            ui.editor_font_family.as_str(),
            ui.heading_font_family.as_str(),
        ];
        let all = &self.fonts.all;
        let mono = [ui.mono_font_family.as_str()];
        let interface = Section::new(t!("settings.typography:sectionTitle"))
            .description(t!("settings.typography:sectionDescription"))
            .row(self.font_row(INTERFACE_FONT, "interfaceFont", all, &used, cx))
            .row(self.font_row(
                MONOSPACE_FONT,
                "monospaceFont",
                &self.fonts.monospace,
                &mono,
                cx,
            ))
            .row(self.size_row(INTERFACE_SIZE, "uiFontSize", &self.interface_size, cx));
        let pane = self.pane.clone();
        let heading_ids: &[&str] = if ui.heading_font_enabled {
            &[HEADING_FONT_ENABLED]
        } else {
            &[HEADING_FONT_ENABLED, HEADING_FONT]
        };
        let separate = self
            .pane
            .row_for(
                heading_ids,
                t!("settings.typography:headingFontEnabled.label"),
                cx,
            )
            .help(t!("settings.typography:headingFontEnabled.description"))
            .toggle(ui.heading_font_enabled, move |checked, _, cx| {
                pane.write(HEADING_FONT_ENABLED, json!(checked), cx);
            });
        let heading = ui
            .heading_font_enabled
            .then(|| self.font_row(HEADING_FONT, "headingFont", all, &used, cx));
        let editor = Section::new(t!("settings.search:tabs.editor"))
            .row(self.font_row(EDITOR_FONT, "editorFont", all, &used, cx))
            .row(separate)
            .rows(heading)
            .row(self.size_row(EDITOR_SIZE, "editorFontSize", &self.editor_size, cx));
        let content = vec![interface.into_any_element(), editor.into_any_element()];
        super::frame(&self.pane, content, cx)
    }
}

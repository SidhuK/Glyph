mod app_icon;
mod custom_themes;
mod previews;
mod theme_card;
mod theme_row;

use glyph_core::settings::{
    CornerRadiusStyle, ThemeMode, WindowFrame, app_settings::CORNER_RADIUS_STYLE, setting_write,
};
use gpui::{
    AppContext as _, Context, Entity, IntoElement, Render, SharedString, Window, prelude::*, px,
};
use serde_json::json;

use self::{
    app_icon::app_icon_section,
    custom_themes::CustomThemes,
    previews::{Backdrop, Layout, layout_preview, mode_preview, window_preview},
    theme_row::ThemeRow,
};
use crate::{
    settings::{
        pane::Pane,
        parts::{Section, SettingsRow, Tile, TilePicker},
    },
    t,
    theme::Appearance,
};

const MODE: &str = "appearance-theme-mode";
const FOLIO: &str = "appearance-layout-folio-mode";
const FRAME: &str = "appearance-window-frame";
const CORNERS: &str = "appearance-corner-radius";

fn text(key: &str) -> SharedString {
    t!(&format!("settings.appearance:{key}"))
}

pub(super) struct AppearancePane {
    pane: Pane,
    light: Entity<ThemeRow>,
    dark: Entity<ThemeRow>,
    custom: Entity<CustomThemes>,
}

impl AppearancePane {
    pub fn new(pane: Pane, cx: &mut Context<Self>) -> Self {
        let row = |appearance, cx: &mut Context<Self>| {
            let pane = pane.clone();
            cx.new(|_| ThemeRow::new(pane, appearance))
        };
        Self {
            light: row(Appearance::Light, cx),
            dark: row(Appearance::Dark, cx),
            custom: cx.new(|_| CustomThemes::new(pane.clone())),
            pane,
        }
    }

    fn mode_row(&self, cx: &Context<Self>) -> SettingsRow {
        let modes = [ThemeMode::System, ThemeMode::Light, ThemeMode::Dark];
        let tiles = modes.map(|mode| {
            let name = mode.as_str();
            Tile::new(
                mode,
                text(&format!("theme.modes.{name}.label")),
                text(&format!("theme.modes.{name}.description")),
                mode_preview(mode, cx),
            )
        });
        let pane = self.pane.clone();
        let mode = self.pane.settings(cx).ui.theme;
        let picker = TilePicker::new(MODE, Some(mode), tiles.into(), move |mode, _, cx| {
            pane.write(MODE, json!(mode), cx);
        });
        self.pane
            .row(MODE, text("theme.appearance.label"), cx)
            .help(text("theme.appearance.description"))
            .control(picker)
    }

    fn layout_row(&self, cx: &Context<Self>) -> SettingsRow {
        let options = [("default", Layout::Default), ("folio", Layout::Folio)];
        let tiles = options.map(|(name, layout)| {
            Tile::new(
                layout == Layout::Folio,
                text(&format!("layout.folioMode.options.{name}.label")),
                text(&format!("layout.folioMode.options.{name}.description")),
                layout_preview(layout, cx),
            )
        });
        let pane = self.pane.clone();
        let is_folio = self.pane.settings(cx).ui.folio_mode;
        let picker = TilePicker::new(FOLIO, Some(is_folio), tiles.into(), move |folio, _, cx| {
            pane.write(FOLIO, json!(folio), cx);
        });
        self.pane
            .row(FOLIO, text("layout.folioMode.label"), cx)
            .help(text("layout.folioMode.description"))
            .control(picker)
    }

    fn frame_row(&self, cx: &Context<Self>) -> SettingsRow {
        let tiles = [WindowFrame::Frameless, WindowFrame::Frame].map(|frame| {
            let name = frame.as_str();
            Tile::new(
                frame,
                text(&format!("layout.windowFrame.options.{name}.label")),
                text(&format!("layout.windowFrame.options.{name}.description")),
                window_preview(frame, cx),
            )
        });
        let pane = self.pane.clone();
        let frame = self.pane.settings(cx).ui.window_frame;
        let picker = TilePicker::new(FRAME, Some(frame), tiles.into(), move |frame, _, cx| {
            pane.write(FRAME, json!(frame), cx);
        });
        self.pane
            .row(FRAME, text("layout.windowFrame.label"), cx)
            .help(text("layout.windowFrame.description"))
            .control(picker)
    }

    fn corners_row(&self, cx: &Context<Self>) -> SettingsRow {
        let options = [
            (CornerRadiusStyle::Sharp, 0.),
            (CornerRadiusStyle::Default, 6.),
            (CornerRadiusStyle::Round, 12.),
        ];
        let tiles = options.map(|(style, radius)| {
            let name = style.as_str();
            Tile::new(
                style,
                text(&format!("shape.options.{name}.label")),
                text(&format!("shape.options.{name}.description")),
                Backdrop::Themed.pane(px(radius), cx),
            )
            .radius(px(radius))
        });
        let pane = self.pane.clone();
        let style = self.pane.settings(cx).ui.corner_radius_style;
        let picker = TilePicker::new(CORNERS, Some(style), tiles.into(), move |style, _, cx| {
            pane.save(cx, move |core, _| {
                setting_write(core, &CORNER_RADIUS_STYLE, &style)
            });
        });
        self.pane
            .row(CORNERS, text("shape.corners.label"), cx)
            .help(text("shape.corners.description"))
            .control(picker)
    }
}

impl Render for AppearancePane {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mode = Section::new(text("theme.sectionTitle"))
            .row(self.mode_row(cx))
            .row(self.pane.toggle(
                "appearance-translucent-app",
                text("theme.translucentSidebar.label"),
                cx,
            ));
        let layout = Section::new(text("layout.sectionTitle"))
            .row(self.layout_row(cx))
            .row(self.frame_row(cx))
            .row(
                self.pane
                    .choice(
                        "appearance-layout-folio-sort",
                        text("layout.folioSort.label"),
                        cx,
                    )
                    .help(text("layout.folioSort.description")),
            )
            .row(
                self.pane
                    .toggle(
                        "appearance-layout-task-progress-rings",
                        text("layout.taskProgressRings.label"),
                        cx,
                    )
                    .help(text("layout.taskProgressRings.description")),
            );
        let light = Section::new(text("themeCards.light"))
            .placed(self.pane.place(&["appearance-light-theme"], cx))
            .element(self.light.clone());
        let dark = Section::new(text("themeCards.dark"))
            .placed(self.pane.place(&["appearance-dark-theme"], cx))
            .element(self.dark.clone());
        let shape = Section::new(text("shape.sectionTitle")).row(self.corners_row(cx));
        let content = vec![
            mode.into_any_element(),
            layout.into_any_element(),
            light.into_any_element(),
            dark.into_any_element(),
            self.custom.clone().into_any_element(),
            shape.into_any_element(),
            app_icon_section(&self.pane, cx).into_any_element(),
        ];
        super::frame(&self.pane, content, cx)
    }
}

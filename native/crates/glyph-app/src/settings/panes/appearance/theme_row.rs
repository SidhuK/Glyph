use glyph_core::themes::{DEFAULT_DARK_THEME_ID, DEFAULT_LIGHT_THEME_ID, is_custom_theme_id};
use gpui::{
    Context, FontWeight, Hsla, IntoElement, Pixels, Render, ScrollHandle, SharedString, Window,
    div, linear_color_stop, linear_gradient, point, prelude::*, px,
};
use serde_json::json;

use super::{custom_themes::remove_theme, text, theme_card::ThemeCard};
use crate::{
    settings::{
        pane::Pane,
        parts::{ROW_INSET, card_fill},
        view::column_width,
    },
    theme::{ActiveTheme as _, Appearance, ThemeDefinition},
    ui::follows_focus,
};

const GAP: f32 = 14.;
const FADE: f32 = 10.;
const MIN_CARD_WIDTH: f32 = 112.;

pub(super) struct ThemeRow {
    pane: Pane,
    appearance: Appearance,
    scroll: ScrollHandle,
    is_placed: bool,
}

struct Group {
    caption: SharedString,
    themes: Vec<ThemeDefinition>,
}

fn grouped(themes: Vec<ThemeDefinition>, default_id: &str) -> Vec<Group> {
    let (mut custom, built_in): (Vec<_>, Vec<_>) = themes
        .into_iter()
        .partition(|theme| is_custom_theme_id(&theme.id));
    let (default, mut others): (Vec<_>, Vec<_>) = built_in
        .into_iter()
        .partition(|theme| theme.id.as_ref() == default_id);
    let by_label = |theme: &ThemeDefinition| theme.label.to_lowercase();
    custom.sort_by_key(by_label);
    others.sort_by_key(by_label);
    [
        ("default", default),
        ("builtIn", others),
        ("custom", custom),
    ]
    .into_iter()
    .filter(|(_, themes)| !themes.is_empty())
    .map(|(name, themes)| Group {
        caption: text(&format!("themeCards.groups.{name}")),
        themes,
    })
    .collect()
}

fn card_left(groups: &[Group], selected: &str, width: f32) -> Option<f32> {
    let mut left = ROW_INSET;
    for group in groups {
        for theme in &group.themes {
            if theme.id.as_ref() == selected {
                return Some(left);
            }
            left += width + GAP;
        }
        left += 1. + GAP;
    }
    None
}

fn edge(angle: f32, color: Hsla) -> gpui::Div {
    div()
        .absolute()
        .top_0()
        .bottom_0()
        .w(px(FADE))
        .bg(linear_gradient(
            angle,
            linear_color_stop(color.opacity(0.), 0.),
            linear_color_stop(color, 1.),
        ))
}

impl ThemeRow {
    pub fn new(pane: Pane, appearance: Appearance) -> Self {
        Self {
            pane,
            appearance,
            scroll: ScrollHandle::new(),
            is_placed: false,
        }
    }

    fn setting_id(&self) -> &'static str {
        match self.appearance {
            Appearance::Light => "appearance-light-theme",
            Appearance::Dark => "appearance-dark-theme",
        }
    }

    fn center(&mut self, left: Option<f32>, width: f32, visible: f32) {
        if self.is_placed {
            return;
        }
        self.is_placed = true;
        let hidden = left.unwrap_or_default() - (visible - width) / 2.;
        self.scroll.set_offset(point(px(-hidden.max(0.)), px(0.)));
    }

    fn card(&self, theme: ThemeDefinition, width: Pixels, selected: &str) -> ThemeCard {
        let (id, setting) = (theme.id.clone(), self.setting_id());
        let is_selected = theme.id.as_ref() == selected;
        let pane = self.pane.clone();
        let picked = id.clone();
        let card = ThemeCard::new(theme, width, is_selected, move |_, cx| {
            pane.write(setting, json!(picked.as_ref()), cx);
        });
        if !is_custom_theme_id(&id) {
            return card;
        }
        let pane = self.pane.clone();
        card.on_remove(move |_, cx| {
            let id = id.clone();
            pane.save(cx, move |core, _| remove_theme(core, &id));
        })
    }
}

impl Render for ThemeRow {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let selected = self.pane.value(self.setting_id(), cx);
        let selected = selected.as_str().unwrap_or_default().to_owned();
        let default_id = match self.appearance {
            Appearance::Light => DEFAULT_LIGHT_THEME_ID,
            Appearance::Dark => DEFAULT_DARK_THEME_ID,
        };
        let groups = grouped(cx.theme().definitions(self.appearance), default_id);
        let visible = f32::from(column_width(window)) - 2.;
        let width = ((visible - 2. * ROW_INSET - 57.) / 4.).max(MIN_CARD_WIDTH);
        self.center(card_left(&groups, &selected, width), width, visible);
        let theme = cx.theme();
        let (caption_size, ink) = (theme.scale.text.xs, theme.colors.text_tertiary);
        let seam = theme.colors.border_light;
        let count = groups.len();
        let groups = groups.into_iter().enumerate().flat_map(|(index, group)| {
            let cards = group.themes.into_iter();
            let cards: Vec<_> = cards
                .map(|theme| self.card(theme, px(width), &selected))
                .collect();
            let column = div()
                .flex()
                .flex_col()
                .flex_none()
                .gap(px(8.))
                .child(
                    div()
                        .text_size(caption_size)
                        .font_weight(FontWeight::MEDIUM)
                        .line_height(px(15.))
                        .text_color(ink)
                        .child(group.caption),
                )
                .child(div().flex().gap(px(GAP)).children(cards));
            let line = div().flex_none().w(px(1.)).h(px(52.)).mt(px(38.)).bg(seam);
            [Some(column), (index + 1 < count).then_some(line)]
        });
        let groups: Vec<_> = groups.flatten().collect();
        let fill = card_fill(cx);
        div()
            .relative()
            .w_full()
            .child(
                div()
                    .id("theme-cards")
                    .flex()
                    .items_start()
                    .gap(px(GAP))
                    .px(px(ROW_INSET))
                    .pt(px(14.))
                    .pb(px(10.))
                    .overflow_x_scroll()
                    .restrict_scroll_to_axis()
                    .track_scroll(&self.scroll)
                    .children(groups)
                    .child(follows_focus(&self.scroll)),
            )
            .child(edge(270., fill).left_0())
            .child(edge(90., fill).right_0())
    }
}

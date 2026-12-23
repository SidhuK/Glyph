use glyph_core::api::AiProviderKind;
use gpui::{
    Anchor, App, FontWeight, IntoElement, SharedString, Window, div, img, prelude::*, px, relative,
};

use super::text;
use crate::{
    assets::IconName,
    settings::parts::{Tile, TilePicker, card_fill, pill},
    theme::{ActiveTheme as _, color::fade, ring},
    ui::{FloatingSurface, FocusRing as _, Icon, SelectTrigger, popover},
};

const LOGO: f32 = 20.;
const OLLAMA_SCALE: f32 = 0.72;
const MENU_WIDTH: f32 = 160.;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Connection {
    Agents,
    Local,
    Api,
}

impl Connection {
    pub const ALL: [Self; 3] = [Self::Agents, Self::Local, Self::Api];

    pub fn of(provider: AiProviderKind) -> Self {
        let mut all = Self::ALL.into_iter();
        let owner = all.find(|connection| connection.providers().contains(&provider));
        owner.unwrap_or(Self::Agents)
    }

    pub fn providers(self) -> &'static [AiProviderKind] {
        match self {
            Self::Agents => &[
                AiProviderKind::CodexChatgpt,
                AiProviderKind::Cursor,
                AiProviderKind::Grok,
                AiProviderKind::ClaudeCode,
                AiProviderKind::Opencode,
                AiProviderKind::Pi,
            ],
            Self::Local => &[AiProviderKind::Ollama, AiProviderKind::LlamaCpp],
            Self::Api => &[
                AiProviderKind::Openai,
                AiProviderKind::Anthropic,
                AiProviderKind::Gemini,
                AiProviderKind::Openrouter,
                AiProviderKind::OpenaiCompat,
            ],
        }
    }

    const fn preview(self) -> [AiProviderKind; 2] {
        match self {
            Self::Agents => [AiProviderKind::CodexChatgpt, AiProviderKind::ClaudeCode],
            Self::Local => [AiProviderKind::Ollama, AiProviderKind::LlamaCpp],
            Self::Api => [AiProviderKind::Anthropic, AiProviderKind::Gemini],
        }
    }

    pub fn text(self, part: &str) -> SharedString {
        let name = match self {
            Self::Agents => "agents",
            Self::Local => "local",
            Self::Api => "api",
        };
        text(&format!("connection.types.{name}.{part}"))
    }
}

fn provider_label(provider: AiProviderKind) -> &'static str {
    match provider {
        AiProviderKind::CodexChatgpt => "Codex",
        AiProviderKind::Gemini => "Google",
        AiProviderKind::OpenaiCompat => "OpenAI compatible",
        provider => provider.display_name(),
    }
}

fn logo_file(provider: AiProviderKind, is_dark: bool) -> &'static str {
    match (provider, is_dark) {
        (AiProviderKind::Openai | AiProviderKind::OpenaiCompat, false) => "OpenAI_light",
        (AiProviderKind::Openai | AiProviderKind::OpenaiCompat, true) => "openai-light",
        (AiProviderKind::Openrouter, _) => "open-router",
        (AiProviderKind::Anthropic | AiProviderKind::ClaudeCode, _) => "claude-ai",
        (AiProviderKind::Gemini, _) => "google-gemini",
        (AiProviderKind::Ollama, _) => "ollama",
        (AiProviderKind::LlamaCpp, _) => "llamacpp",
        (AiProviderKind::CodexChatgpt, _) => "codex-color",
        (AiProviderKind::Cursor, false) => "cursor-light",
        (AiProviderKind::Cursor, true) => "cursor-dark",
        (AiProviderKind::Grok, false) => "grok-light",
        (AiProviderKind::Grok, true) => "grok-dark",
        (AiProviderKind::Opencode, false) => "opencode-light",
        (AiProviderKind::Opencode, true) => "opencode-dark",
        (AiProviderKind::Pi, false) => "pi-light",
        (AiProviderKind::Pi, true) => "pi-dark",
    }
}

fn logo(provider: AiProviderKind, cx: &App) -> gpui::AnyElement {
    let is_dark = cx.theme().is_dark();
    let path = format!("logos/{}.svg", logo_file(provider, is_dark));
    if provider == AiProviderKind::Openrouter && is_dark {
        return gpui::svg()
            .path(path)
            .size(px(LOGO))
            .text_color(gpui::white())
            .into_any_element();
    }
    let width = match provider {
        AiProviderKind::Ollama => LOGO * OLLAMA_SCALE,
        _ => LOGO,
    };
    img(path).w(px(width)).h(px(LOGO)).into_any_element()
}

pub(super) fn connection_picker(
    current: AiProviderKind,
    on_pick: impl Fn(AiProviderKind, &mut Window, &mut App) + 'static,
    cx: &App,
) -> TilePicker<Connection> {
    let theme = cx.theme();
    let tiles = Connection::ALL.map(|connection| {
        let preview = div()
            .flex()
            .size_full()
            .items_center()
            .justify_center()
            .gap(px(6.))
            .rounded(theme.radius.md)
            .bg(card_fill(cx))
            .shadow(vec![ring(1., theme.colors.border_default)])
            .children(connection.preview().map(|provider| logo(provider, cx)));
        Tile::new(
            connection,
            connection.text("label"),
            connection.text("description"),
            preview,
        )
    });
    TilePicker::new(
        "ai-connection",
        Some(Connection::of(current)),
        tiles.into(),
        move |connection: Connection, window, cx| {
            on_pick(connection.providers()[0], window, cx);
        },
    )
}

pub(super) fn provider_menu(
    current: AiProviderKind,
    on_pick: impl Fn(AiProviderKind, &mut Window, &mut App) + Clone + 'static,
    cx: &App,
) -> gpui_base::Popover {
    let connection = Connection::of(current);
    let pill = pill(cx);
    let trigger = SelectTrigger::filled(provider_label(current), pill.fill, pill.hovered);
    popover("ai-provider")
        .anchor(Anchor::TopRight)
        .trigger(trigger)
        .w(px(MENU_WIDTH))
        .content(move |_, _, cx| {
            let theme = cx.theme();
            let colors = theme.colors;
            let menu = cx.entity().downgrade();
            let header = div()
                .pt(px(6.))
                .px(px(8.))
                .pb(px(8.))
                .mb(px(2.))
                .border_b_1()
                .border_color(fade(colors.border_light, 68.))
                .text_size(theme.scale.text.xs)
                .child(
                    div()
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors.text_primary)
                        .child(connection.text("label")),
                )
                .child(
                    div()
                        .mt(px(2.))
                        .line_height(relative(1.35))
                        .text_color(colors.text_secondary)
                        .child(connection.text("description")),
                );
            let options = connection.providers().iter().map(|&provider| {
                let (on_pick, menu) = (on_pick.clone(), menu.clone());
                div()
                    .id(provider.key())
                    .flex()
                    .items_center()
                    .gap(px(10.))
                    .py(px(6.))
                    .px(px(8.))
                    .rounded(theme.radius.md)
                    .text_size(theme.scale.text.sm)
                    .text_color(colors.text_primary)
                    .hover(move |style| style.bg(colors.bg_hover))
                    .tab_index(0)
                    .inner_focus_ring(cx)
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .size(px(24.))
                            .items_center()
                            .justify_center()
                            .child(logo(provider, cx)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .child(provider_label(provider)),
                    )
                    .when(provider == current, |option| {
                        option.child(
                            Icon::new(IconName::Tick02Icon)
                                .size(px(14.))
                                .color(colors.text_secondary),
                        )
                    })
                    .on_click(move |_, window, cx| {
                        on_pick(provider, window, cx);
                        let closed = menu.update(cx, |menu, cx| menu.dismiss(window, cx));
                        if let Err(error) = closed {
                            tracing::debug!(%error, "the provider menu was already closed");
                        }
                    })
            });
            FloatingSurface::new()
                .w_full()
                .p(px(6.))
                .child(header)
                .children(options)
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::AppAssets;
    use gpui::AssetSource as _;

    #[test]
    fn every_provider_has_a_place_and_logos() {
        for connection in Connection::ALL {
            for &provider in connection.providers() {
                assert_eq!(Connection::of(provider), connection);
                for is_dark in [false, true] {
                    let path = format!("logos/{}.svg", logo_file(provider, is_dark));
                    assert!(AppAssets.load(&path).unwrap().is_some(), "{path}");
                }
            }
        }
        let count: usize = Connection::ALL
            .iter()
            .map(|one| one.providers().len())
            .sum();
        assert_eq!(count, 13);
    }
}

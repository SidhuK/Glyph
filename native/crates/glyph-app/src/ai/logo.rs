use glyph_core::api::AiProviderKind;
use gpui::App;

use crate::{theme::ActiveTheme as _, ui::Picture};

pub fn logo_file(provider: AiProviderKind, is_dark: bool) -> &'static str {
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

pub fn provider_logo(provider: AiProviderKind, cx: &App) -> Picture {
    let is_dark = cx.theme().is_dark();
    let is_black = matches!(
        provider,
        AiProviderKind::Openrouter | AiProviderKind::Ollama
    );
    Picture::new(format!("logos/{}.svg", logo_file(provider, is_dark)))
        .tint((is_black && is_dark).then(gpui::white))
}

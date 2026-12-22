use std::sync::LazyLock;

use regex::Regex;

use crate::ai_rig::types::{AiProfile, AiProviderKind};

static DATE_SUFFIX: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)[-@](?:\d{8}|\d{4}-\d{2}-\d{2}|latest)$").expect("date suffix compiles")
});
static MODEL_SIZE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^\d+(\.\d+)?[bkm]$").expect("model size compiles"));

pub fn active_profile<'a>(
    profiles: &'a [AiProfile],
    active_id: Option<&str>,
) -> Option<&'a AiProfile> {
    profiles
        .iter()
        .find(|profile| Some(profile.id.as_str()) == active_id)
        .or_else(|| profiles.first())
}

pub fn logo_provider(provider: AiProviderKind, model: &str) -> AiProviderKind {
    if provider != AiProviderKind::Openrouter {
        return provider;
    }
    let model = model.to_lowercase();
    [
        ("openai", AiProviderKind::Openai),
        ("anthropic", AiProviderKind::Anthropic),
        ("claude", AiProviderKind::Anthropic),
        ("gemini", AiProviderKind::Gemini),
        ("google", AiProviderKind::Gemini),
        ("ollama", AiProviderKind::Ollama),
        ("llama.cpp", AiProviderKind::LlamaCpp),
        ("llama_cpp", AiProviderKind::LlamaCpp),
    ]
    .into_iter()
    .find(|(keyword, _)| model.contains(keyword))
    .map_or(provider, |(_, provider)| provider)
}

fn is_whole_number(text: &str) -> bool {
    !text.is_empty() && text.chars().all(|digit| digit.is_ascii_digit())
}

fn readable_word(token: &str) -> String {
    let is_acronym = ["gpt", "ai", "llm", "vl"].contains(&token.to_lowercase().as_str());
    if is_acronym || MODEL_SIZE.is_match(token) {
        return token.to_uppercase();
    }
    let mut letters = token.chars();
    match (letters.next(), letters.next()) {
        (Some(first), Some(second))
            if first.is_ascii_alphabetic() && second.is_ascii_alphabetic() =>
        {
            format!("{}{}", first.to_ascii_uppercase(), &token[1..])
        }
        _ => token.to_string(),
    }
}

pub fn format_model_id(id: &str) -> String {
    let name = id.rsplit('/').next().unwrap_or(id);
    let name = DATE_SUFFIX.replace(name, "");
    let mut words: Vec<String> = Vec::new();
    for token in name
        .split(|letter: char| matches!(letter, '-' | '_' | ':') || letter.is_whitespace())
        .filter(|token| !token.is_empty())
    {
        let previous = words
            .last_mut()
            .filter(|word| is_whole_number(token) && word.split('.').all(is_whole_number));
        match previous {
            Some(version) => version.push_str(&format!(".{token}")),
            None => words.push(readable_word(token)),
        }
    }
    if words.is_empty() {
        id.to_string()
    } else {
        words.join(" ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meta_llama_models_are_not_llama_cpp() {
        let logo = |model| logo_provider(AiProviderKind::Openrouter, model);
        assert_eq!(
            logo("meta-llama/llama-3.1-8b-instruct"),
            AiProviderKind::Openrouter
        );
        assert_eq!(logo("local/llama.cpp-qwen"), AiProviderKind::LlamaCpp);
        assert_eq!(logo("local/llama_cpp-qwen"), AiProviderKind::LlamaCpp);
    }

    #[test]
    fn raw_ids_become_readable_names() {
        for (id, name) in [
            ("claude-opus-5-5", "Claude Opus 5.5"),
            ("claude-sonnet-4-5-20250929", "Claude Sonnet 4.5"),
            ("gpt-4o-mini-2024-07-18", "GPT 4o Mini"),
            ("anthropic/claude-3.5-sonnet", "Claude 3.5 Sonnet"),
            ("models/gemini-2.5-pro", "Gemini 2.5 Pro"),
            ("qwen2.5:7b", "Qwen2.5 7B"),
            ("o3-mini", "o3 Mini"),
        ] {
            assert_eq!(format_model_id(id), name);
        }
    }
}

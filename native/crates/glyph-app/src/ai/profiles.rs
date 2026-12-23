use glyph_core::{
    Core,
    ai_chat::models::active_profile,
    api::{
        AiModel, AiProfile, AiProviderKind, ai_active_profile_get, ai_active_profile_set,
        ai_profiles_list,
    },
};

pub struct Profiles {
    pub all: Vec<AiProfile>,
    pub active: Option<AiProfile>,
}

pub fn read_profiles(core: &Core, window: &str) -> Result<Profiles, String> {
    let all = ai_profiles_list(core, window)?;
    let stored = ai_active_profile_get(core, window)?;
    let active = active_profile(&all, stored.as_deref()).cloned();
    if let Some(active) = &active
        && stored.as_deref() != Some(active.id.as_str())
    {
        ai_active_profile_set(core, window, Some(active.id.clone()))?;
    }
    Ok(Profiles { all, active })
}

pub fn has_effort(provider: AiProviderKind) -> bool {
    matches!(
        provider,
        AiProviderKind::CodexChatgpt | AiProviderKind::Pi | AiProviderKind::Grok
    )
}

pub fn with_model(profile: &AiProfile, id: &str, models: &[AiModel]) -> AiProfile {
    let model = models.iter().find(|model| model.id == id);
    let current = profile.reasoning_effort.clone();
    let offered = model.and_then(|model| model.reasoning_effort.as_deref());
    let is_offered = offered
        .unwrap_or_default()
        .iter()
        .any(|option| Some(&option.effort) == current.as_ref());
    let fallback = model.and_then(|model| model.default_reasoning_effort.clone());
    let effort = match is_offered {
        true => current,
        false => fallback.or(current),
    };
    AiProfile {
        model: id.to_owned(),
        reasoning_effort: effort.filter(|_| has_effort(profile.provider)),
        ..profile.clone()
    }
}

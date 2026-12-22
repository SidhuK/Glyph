use super::helpers::{
    alternate_openai_base_url, apply_extra_headers, http_client, ollama_api_url, parse_base_url,
};
use super::local_secrets;
use super::store::{ensure_default_profiles, read_store, store_path_for_space, write_store};
use super::types::{AiModel, AiProviderKind, AiReasoningEffortOption};
use crate::ai_codex::transport::rpc_call;
use crate::Core;

#[derive(serde::Deserialize)]
struct OpenAIModelsResp {
    data: Vec<OpenAIModelItem>,
}

#[derive(serde::Deserialize)]
struct OpenAIModelItem {
    id: String,
}

async fn list_openai_like(
    client: &reqwest::Client,
    profile: &super::types::AiProfile,
    api_key: &str,
) -> Result<Vec<AiModel>, String> {
    let base = parse_base_url(profile)?.to_string();
    let mut candidate_bases = vec![base.clone()];
    if matches!(profile.provider, AiProviderKind::LlamaCpp) {
        if let Some(alt) = alternate_openai_base_url(&base) {
            if !candidate_bases.iter().any(|candidate| candidate == &alt) {
                candidate_bases.push(alt);
            }
        }
    }

    let mut last_error: Option<String> = None;
    for base in candidate_bases {
        let url = reqwest::Url::parse(&base)
            .map_err(|_| "invalid base_url".to_string())?
            .join("models")
            .map_err(|e| e.to_string())?;

        let mut req = client.get(url);
        req = apply_extra_headers(req, profile);
        if !api_key.is_empty() {
            req = req.bearer_auth(api_key);
        }

        let resp = match req.send().await {
            Ok(resp) => resp,
            Err(error) => {
                last_error = Some(error.to_string());
                continue;
            }
        };
        if !resp.status().is_success() {
            let status = resp.status();
            let text = resp.text().await.unwrap_or_default();
            last_error = Some(format!("model list failed ({status}): {text}"));
            continue;
        }

        let parsed: OpenAIModelsResp = match resp.json().await {
            Ok(parsed) => parsed,
            Err(error) => {
                last_error = Some(error.to_string());
                continue;
            }
        };
        let mut models: Vec<AiModel> = parsed
            .data
            .into_iter()
            .map(|m| AiModel {
                name: m.id.clone(),
                id: m.id,
                reasoning_effort: None,
                default_reasoning_effort: None,
            })
            .collect();
        models.sort_by(|a, b| a.id.cmp(&b.id));
        return Ok(models);
    }

    Err(last_error.unwrap_or_else(|| "model list failed".to_string()))
}

#[derive(serde::Deserialize)]
struct OllamaTagsResp {
    models: Vec<OllamaModelItem>,
}

#[derive(serde::Deserialize)]
struct OllamaModelItem {
    name: String,
}

async fn list_ollama(
    client: &reqwest::Client,
    profile: &super::types::AiProfile,
) -> Result<Vec<AiModel>, String> {
    let url = ollama_api_url(profile, "api/tags")?;

    let mut req = client.get(url);
    req = apply_extra_headers(req, profile);

    let resp = req.send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("model list failed ({status}): {text}"));
    }

    let parsed: OllamaTagsResp = resp.json().await.map_err(|e| e.to_string())?;
    let mut models: Vec<AiModel> = parsed
        .models
        .into_iter()
        .map(|m| AiModel {
            name: m.name.clone(),
            id: m.name,
            reasoning_effort: None,
            default_reasoning_effort: None,
        })
        .collect();
    models.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(models)
}

#[derive(serde::Deserialize)]
struct OpenRouterResp {
    data: Vec<OpenRouterModel>,
}

#[derive(serde::Deserialize)]
struct OpenRouterModel {
    id: String,
    #[serde(default)]
    name: Option<String>,
}

async fn list_openrouter(
    client: &reqwest::Client,
    profile: &super::types::AiProfile,
    api_key: &str,
) -> Result<Vec<AiModel>, String> {
    let base = parse_base_url(profile)?;
    let url = base.join("models").map_err(|e| e.to_string())?;

    let mut req = client.get(url).bearer_auth(api_key);
    req = apply_extra_headers(req, profile);

    let resp = req.send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("model list failed ({status}): {text}"));
    }

    let parsed: OpenRouterResp = resp.json().await.map_err(|e| e.to_string())?;
    let mut models: Vec<AiModel> = parsed
        .data
        .into_iter()
        .map(|m| AiModel {
            name: m.name.unwrap_or_else(|| m.id.clone()),
            id: m.id,
            reasoning_effort: None,
            default_reasoning_effort: None,
        })
        .collect();
    models.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(models)
}

#[derive(serde::Deserialize)]
struct AnthropicResp {
    data: Vec<AnthropicModel>,
}

#[derive(serde::Deserialize)]
struct AnthropicModel {
    id: String,
    #[serde(default)]
    display_name: Option<String>,
}

async fn list_anthropic(
    client: &reqwest::Client,
    profile: &super::types::AiProfile,
    api_key: &str,
) -> Result<Vec<AiModel>, String> {
    let base = parse_base_url(profile)?;
    let url = base.join("v1/models").map_err(|e| e.to_string())?;

    let mut req = client
        .get(url)
        .header("x-api-key", api_key)
        .header("anthropic-version", "2023-06-01");
    req = apply_extra_headers(req, profile);

    let resp = req.send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("model list failed ({status}): {text}"));
    }

    let parsed: AnthropicResp = resp.json().await.map_err(|e| e.to_string())?;
    let mut models: Vec<AiModel> = parsed
        .data
        .into_iter()
        .map(|m| AiModel {
            name: m.display_name.unwrap_or_else(|| m.id.clone()),
            id: m.id,
            reasoning_effort: None,
            default_reasoning_effort: None,
        })
        .collect();
    models.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(models)
}

#[derive(serde::Deserialize)]
struct GeminiResp {
    models: Option<Vec<GeminiModel>>,
}

#[derive(serde::Deserialize)]
#[serde(rename_all = "camelCase")]
struct GeminiModel {
    name: String,
    display_name: Option<String>,
}

async fn list_gemini(
    client: &reqwest::Client,
    profile: &super::types::AiProfile,
    api_key: &str,
) -> Result<Vec<AiModel>, String> {
    let base = parse_base_url(profile)?;
    let mut url = base.join("v1beta/models").map_err(|e| e.to_string())?;
    url.query_pairs_mut().append_pair("key", api_key);

    let mut req = client.get(url);
    req = apply_extra_headers(req, profile);

    let resp = req.send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        let status = resp.status();
        let text = resp.text().await.unwrap_or_default();
        return Err(format!("model list failed ({status}): {text}"));
    }

    let parsed: GeminiResp = resp.json().await.map_err(|e| e.to_string())?;
    let mut models: Vec<AiModel> = parsed
        .models
        .unwrap_or_default()
        .into_iter()
        .map(|m| {
            let id = m
                .name
                .strip_prefix("models/")
                .unwrap_or(&m.name)
                .to_string();
            AiModel {
                name: m.display_name.unwrap_or_else(|| id.clone()),
                id,
                reasoning_effort: None,
                default_reasoning_effort: None,
            }
        })
        .collect();
    models.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(models)
}

fn parse_codex_model_item(value: &serde_json::Value) -> Option<AiModel> {
    let id = value
        .get("id")
        .or_else(|| value.get("model"))
        .and_then(|v| v.as_str())
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())?;
    let name = value
        .get("name")
        .or_else(|| value.get("displayName"))
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .unwrap_or_else(|| id.clone());
    let parse_effort_option = |entry: &serde_json::Value| -> Option<AiReasoningEffortOption> {
        if let Some(text) = entry.as_str() {
            let effort = text.trim();
            if effort.is_empty() {
                return None;
            }
            return Some(AiReasoningEffortOption {
                effort: effort.to_string(),
                description: None,
            });
        }

        let effort = entry
            .get("effort")
            .or_else(|| entry.get("reasoningEffort"))
            .or_else(|| entry.get("id"))
            .or_else(|| entry.get("value"))
            .and_then(|v| v.as_str())
            .map(str::trim)
            .filter(|s| !s.is_empty())?;

        let description = entry
            .get("description")
            .or_else(|| entry.get("label"))
            .and_then(|v| v.as_str())
            .map(|s| s.to_string());

        Some(AiReasoningEffortOption {
            effort: effort.to_string(),
            description,
        })
    };
    let reasoning_effort_value = value
        .get("reasoningEffort")
        .or_else(|| value.get("reasoning_effort"))
        .or_else(|| value.get("supportedReasoningEfforts"))
        .or_else(|| value.get("reasoning"))
        .or_else(|| value.get("effortOptions"));
    let reasoning_effort = if let Some(arr) = reasoning_effort_value.and_then(|v| v.as_array()) {
        Some(
            arr.iter()
                .filter_map(parse_effort_option)
                .collect::<Vec<_>>(),
        )
    } else if let Some(obj) = reasoning_effort_value.and_then(|v| v.as_object()) {
        obj.get("available")
            .or_else(|| obj.get("options"))
            .or_else(|| obj.get("supported"))
            .or_else(|| obj.get("values"))
            .and_then(|v| v.as_array())
            .map(|arr| {
                arr.iter()
                    .filter_map(parse_effort_option)
                    .collect::<Vec<_>>()
            })
    } else {
        None
    }
    .filter(|arr| !arr.is_empty());
    let default_reasoning_effort = value
        .get("defaultReasoningEffort")
        .or_else(|| value.get("default_reasoning_effort"))
        .or_else(|| value.pointer("/reasoningEffort/default"))
        .or_else(|| value.pointer("/reasoning/default"))
        .or_else(|| value.pointer("/reasoning/defaultEffort"))
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string());

    Some(AiModel {
        id,
        name,
        reasoning_effort,
        default_reasoning_effort,
    })
}

async fn list_codex_models(core: Core) -> Result<Vec<AiModel>, String> {
    let result = rpc_call(
        core,
        "model/list",
        serde_json::json!({}),
        std::time::Duration::from_secs(20),
    )
    .await?;

    let list = if let Some(arr) = result.as_array() {
        arr
    } else if let Some(arr) = result.get("items").and_then(|v| v.as_array()) {
        arr
    } else if let Some(arr) = result.get("models").and_then(|v| v.as_array()) {
        arr
    } else if let Some(arr) = result.get("data").and_then(|v| v.as_array()) {
        arr
    } else {
        return Err("codex model/list returned no model array".to_string());
    };

    let mut models: Vec<AiModel> = list.iter().filter_map(parse_codex_model_item).collect();
    models.sort_by(|a, b| a.name.cmp(&b.name));
    if models.is_empty() {
        return Err("codex model/list returned an empty model set".to_string());
    }
    Ok(models)
}

pub async fn ai_models_list(
    core: &Core,
    window: &str,
    profile_id: String,
    provider: Option<AiProviderKind>,
) -> Result<Vec<AiModel>, String> {
    core.run(load_models(
        core.clone(),
        window.to_string(),
        profile_id,
        provider,
    ))
    .await
}

async fn load_models(
    core: Core,
    window: String,
    profile_id: String,
    provider: Option<AiProviderKind>,
) -> Result<Vec<AiModel>, String> {
    let space_root = core
        .space()
        .root_for_window(&window)
        .map_err(|_| "Open a space to manage AI settings".to_string())?;
    let path = store_path_for_space(&core, Some(&space_root))?;
    let mut store = read_store(&path);
    ensure_default_profiles(&mut store);
    let _ = write_store(&path, &store);

    let profile = store
        .profiles
        .iter()
        .find(|p| p.id == profile_id)
        .cloned()
        .ok_or_else(|| "unknown profile".to_string())?;
    let effective_provider = provider.unwrap_or_else(|| profile.provider.clone());

    let client = http_client()?;
    let api_key = local_secrets::secret_get(&space_root, &profile.id)
        .ok()
        .flatten()
        .unwrap_or_default();
    let api_key = api_key.trim().to_string();

    let needs_key = matches!(
        effective_provider,
        AiProviderKind::Openai
            | AiProviderKind::Openrouter
            | AiProviderKind::Anthropic
            | AiProviderKind::Gemini
    );
    if needs_key && api_key.is_empty() {
        return Err("API key not set for this profile".to_string());
    }

    match effective_provider {
        AiProviderKind::Openai | AiProviderKind::OpenaiCompat | AiProviderKind::LlamaCpp => {
            list_openai_like(&client, &profile, &api_key).await
        }
        AiProviderKind::Ollama => list_ollama(&client, &profile).await,
        AiProviderKind::Openrouter => list_openrouter(&client, &profile, &api_key).await,
        AiProviderKind::Anthropic => list_anthropic(&client, &profile, &api_key).await,
        AiProviderKind::Gemini => list_gemini(&client, &profile, &api_key).await,
        AiProviderKind::CodexChatgpt => list_codex_models(core).await,
        AiProviderKind::ClaudeCode => crate::ai_claude_code::list_models(&space_root, &profile),
        AiProviderKind::Cursor => crate::ai_cursor::list_models(&profile).await,
        AiProviderKind::Grok => crate::ai_grok::list_models(&profile).await,
        AiProviderKind::Opencode => crate::ai_opencode::list_models(&space_root).await,
        AiProviderKind::Pi => crate::ai_pi::list_models(&space_root).await,
    }
}

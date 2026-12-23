use serde_json::{json, Value};

use super::context::{with_selected_passage, AttachedContext, SelectedPassage};
use crate::ai_rig::context::{ai_context_build, AiContextManifest};
use crate::ai_rig::types::AiMessageContextItem;
use crate::Core;

#[derive(Clone, Debug)]
pub struct PromptContext {
    pub payload: String,
    pub manifest: Value,
    pub items: Vec<AiMessageContextItem>,
}

fn stored_manifest(manifest: &AiContextManifest) -> Value {
    let items: Vec<Value> = manifest
        .items
        .iter()
        .map(|item| {
            json!({
                "kind": item.kind,
                "label": item.label,
                "chars": item.chars,
                "estTokens": item.est_tokens,
                "truncated": item.truncated,
            })
        })
        .collect();
    json!({
        "items": items,
        "totalChars": manifest.total_chars,
        "estTokens": manifest.est_tokens,
    })
}

pub fn build_prompt_context(
    core: &Core,
    window: &str,
    attached: &AttachedContext,
    selection: Option<&SelectedPassage>,
) -> Result<PromptContext, String> {
    let request = attached.build_request();
    let attachments = request.attachments.iter().map(|item| AiMessageContextItem {
        kind: item.kind.clone(),
        label: item.label.clone().unwrap_or_default(),
    });
    let items = selection
        .map(|selection| AiMessageContextItem {
            kind: "selection".to_string(),
            label: selection.label.clone(),
        })
        .into_iter()
        .chain(attachments)
        .collect();
    let mut built = ai_context_build(core, window, request)?;
    if let Some(selection) = selection {
        built = with_selected_passage(built, selection);
    }
    Ok(PromptContext {
        manifest: stored_manifest(&built.manifest),
        payload: built.payload,
        items,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ai_rig::context::AiContextManifestItem;

    #[test]
    fn the_audit_manifest_keeps_its_stored_names() {
        let manifest = AiContextManifest {
            items: vec![AiContextManifestItem {
                kind: "file".to_string(),
                label: "a.md".to_string(),
                chars: 8,
                est_tokens: 2,
                truncated: false,
            }],
            total_chars: 8,
            est_tokens: 2,
        };
        assert_eq!(
            stored_manifest(&manifest),
            json!({
                "items": [{
                    "kind": "file",
                    "label": "a.md",
                    "chars": 8,
                    "estTokens": 2,
                    "truncated": false,
                }],
                "totalChars": 8,
                "estTokens": 2,
            })
        );
    }
}

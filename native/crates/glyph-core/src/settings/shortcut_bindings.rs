use std::collections::{BTreeMap, HashMap};

use serde_json::Value;

use super::write::announce;
use super::SettingsScope;
use crate::shortcuts::{
    shortcut_action, shortcut_actions, validate_configurable_shortcut, AppCommand, Shortcut,
};
use crate::Core;

pub(super) const SHORTCUT_BINDINGS: &str = "shortcuts.bindings";
const SHORTCUTS_VERSION_KEY: &str = "shortcuts.version";
const SHORTCUTS_VERSION: u32 = 1;

pub type ShortcutBindings = BTreeMap<String, Option<Shortcut>>;

fn default_binding(action: &AppCommand) -> Option<Shortcut> {
    action.default_binding.as_ref().map(Shortcut::normalized)
}

fn readable_bindings(value: Option<&Value>) -> ShortcutBindings {
    value
        .and_then(Value::as_object)
        .into_iter()
        .flatten()
        .filter(|(id, _)| shortcut_action(id).is_some())
        .filter_map(|(id, stored)| {
            let binding = if stored.is_null() {
                None
            } else {
                Some(
                    Shortcut::from_value(stored)
                        .filter(|shortcut| validate_configurable_shortcut(shortcut).is_ok())?,
                )
            };
            Some((id.clone(), binding))
        })
        .collect()
}

pub fn effective_shortcut_bindings(overrides: &ShortcutBindings) -> ShortcutBindings {
    let mut effective: ShortcutBindings = shortcut_actions()
        .map(|action| (action.id.clone(), default_binding(action)))
        .collect();
    let mut claimed: HashMap<String, &str> = shortcut_actions()
        .filter_map(|action| Some((default_binding(action)?.signature(), action.id.as_str())))
        .collect();
    for action in shortcut_actions() {
        let Some(requested) = overrides.get(&action.id) else {
            continue;
        };
        let default_signature = default_binding(action).map(|binding| binding.signature());
        if let Some(signature) = &default_signature {
            claimed.remove(signature);
        }
        let Some(requested) = requested else {
            effective.insert(action.id.clone(), None);
            continue;
        };
        if claimed.contains_key(&requested.signature()) {
            if let Some(signature) = default_signature {
                claimed.insert(signature, &action.id);
            }
            continue;
        }
        claimed.insert(requested.signature(), &action.id);
        effective.insert(action.id.clone(), Some(requested.normalized()));
    }
    effective
}

pub(super) fn sanitize_shortcut_bindings(value: Option<&Value>) -> ShortcutBindings {
    sanitized(readable_bindings(value))
}

fn sanitized(overrides: ShortcutBindings) -> ShortcutBindings {
    let effective = effective_shortcut_bindings(&overrides);
    overrides
        .into_iter()
        .filter_map(|(id, requested)| {
            let default = default_binding(shortcut_action(&id)?);
            let kept = match requested {
                None => None,
                Some(_) => Some(effective.get(&id).cloned().flatten()?),
            };
            (kept != default).then_some((id, kept))
        })
        .collect()
}

pub fn find_shortcut_conflict(
    binding: &Shortcut,
    overrides: &ShortcutBindings,
    excluding_action_id: Option<&str>,
) -> Option<&'static str> {
    let signature = binding.signature();
    let effective = effective_shortcut_bindings(overrides);
    shortcut_actions()
        .map(|action| action.id.as_str())
        .filter(|id| Some(*id) != excluding_action_id)
        .find(|id| {
            effective
                .get(*id)
                .and_then(Option::as_ref)
                .is_some_and(|existing| existing.signature() == signature)
        })
}

pub fn shortcut_binding_set(
    core: &Core,
    action_id: &str,
    binding: Option<&Shortcut>,
) -> Result<ShortcutBindings, String> {
    let action = shortcut_action(action_id)
        .ok_or_else(|| format!("Unknown shortcut action: {action_id}"))?;
    let binding = binding.map(Shortcut::normalized);
    if let Some(binding) = &binding {
        validate_configurable_shortcut(binding)?;
    }
    save(core, |current| {
        if let Some(binding) = &binding {
            if let Some(conflict) = find_shortcut_conflict(binding, current, Some(action_id)) {
                return Err(format!("Shortcut already used by {conflict}"));
            }
        }
        if binding == default_binding(action) {
            current.remove(action_id);
        } else {
            current.insert(action_id.to_string(), binding);
        }
        Ok(())
    })
}

pub fn shortcut_binding_reset(core: &Core, action_id: &str) -> Result<ShortcutBindings, String> {
    save(core, |current| {
        current.remove(action_id);
        Ok(())
    })
}

fn save(
    core: &Core,
    change: impl FnOnce(&mut ShortcutBindings) -> Result<(), String>,
) -> Result<ShortcutBindings, String> {
    let bindings = core.settings().update(|entries| {
        let mut bindings = sanitize_shortcut_bindings(entries.get(SHORTCUT_BINDINGS));
        change(&mut bindings)?;
        let bindings = sanitized(bindings);
        let json = serde_json::to_value(&bindings).map_err(|error| error.to_string())?;
        entries.insert(SHORTCUTS_VERSION_KEY.to_string(), SHORTCUTS_VERSION.into());
        entries.insert(SHORTCUT_BINDINGS.to_string(), json);
        Ok(bindings)
    })?;
    announce(core, &SettingsScope::Global, &[SHORTCUT_BINDINGS]);
    Ok(bindings)
}

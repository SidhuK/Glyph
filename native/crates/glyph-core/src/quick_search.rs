use serde::Deserialize;

use crate::events::CoreEvent;
use crate::windows::MAIN_WINDOW_LABEL;
use crate::{databases, deeplink, Core};

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(tag = "kind", rename_all = "lowercase")]
pub enum QuickSearchTarget {
    Note { path: String },
    Collection { id: String },
}

pub fn quick_search_open_in_main(core: &Core, target: QuickSearchTarget) -> Result<(), String> {
    let space = core.space().root_for_window_label(MAIN_WINDOW_LABEL)?;
    match target {
        QuickSearchTarget::Note { path } => {
            let action = deeplink::validated_open_note(&space, &path)?;
            deeplink::dispatch_action(core, action);
        }
        QuickSearchTarget::Collection { id } => {
            let store = databases::load_store(&space)?;
            if !store.databases.iter().any(|entry| entry.id == id) {
                return Err("collection not found".to_string());
            }
            core.emit_to(MAIN_WINDOW_LABEL, CoreEvent::OpenCollection { id });
        }
    }
    Ok(())
}

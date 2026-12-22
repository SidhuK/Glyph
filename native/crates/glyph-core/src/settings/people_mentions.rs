use super::editor_settings::EDITOR_ENABLE_PEOPLE_MENTIONS_AS_TAGS;
use super::write::setting_write;
use crate::index::commands::index_rebuild;
use crate::index::{people_mentions_as_tags_enabled, set_people_mentions_as_tags_enabled};
use crate::Core;

pub fn people_mentions_as_tags_sync(core: &Core) {
    let entries = core.settings().entries();
    set_people_mentions_as_tags_enabled(EDITOR_ENABLE_PEOPLE_MENTIONS_AS_TAGS.load(&entries));
}

pub fn people_mentions_as_tags_set(core: &Core, window: &str, enabled: bool) -> Result<(), String> {
    let previous = people_mentions_as_tags_enabled();
    let has_space = core.space().root_for_window(window).is_ok();
    let rebuild = || {
        if has_space {
            index_rebuild(core, window).map(|_| ())
        } else {
            Ok(())
        }
    };
    set_people_mentions_as_tags_enabled(enabled);
    rebuild()
        .and_then(|()| setting_write(core, &EDITOR_ENABLE_PEOPLE_MENTIONS_AS_TAGS, &enabled))
        .inspect_err(|_| {
            set_people_mentions_as_tags_enabled(previous);
            if let Err(error) = rebuild() {
                tracing::error!(%error, "could not rebuild the index after a failed change");
            }
        })
}

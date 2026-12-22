pub mod build;
pub mod inbox;
pub mod parse;

pub use build::{build_note_deeplink, is_glyph_deeplink, is_same_space_path, NoteLinkError};
pub use parse::{parse_deeplink_url, DeeplinkAction, DeeplinkError};

use crate::Core;
use serde::Serialize;
use std::collections::VecDeque;
use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};
use tracing::warn;

use crate::windows::MAIN_WINDOW_LABEL;

const OS_DEDUPE_WINDOW: Duration = Duration::from_millis(400);
const MAX_PENDING: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DeeplinkSource {
    Os,
    InApp,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeeplinkEvent {
    pub id: u64,
    #[serde(flatten)]
    pub action: DeeplinkAction,
}

#[derive(Debug, Clone, Serialize)]
pub struct DeeplinkErrorPayload {
    pub id: u64,
    pub code: &'static str,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct PendingDeeplinks {
    pub actions: Vec<DeeplinkEvent>,
    pub errors: Vec<DeeplinkErrorPayload>,
}

#[derive(Default)]
pub struct DeeplinkState {
    actions: Mutex<VecDeque<DeeplinkEvent>>,
    errors: Mutex<VecDeque<DeeplinkErrorPayload>>,
    recent_os_urls: Mutex<VecDeque<(String, Instant)>>,
    next_id: AtomicU64,
}

fn push_bounded<T>(queue: &Mutex<VecDeque<T>>, item: T) {
    let mut queue = queue
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    queue.push_back(item);
    while queue.len() > MAX_PENDING {
        queue.pop_front();
    }
}

fn drain<T>(queue: &Mutex<VecDeque<T>>) -> Vec<T> {
    queue
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
        .drain(..)
        .collect()
}

impl DeeplinkState {
    pub(crate) fn has_pending(&self) -> bool {
        if !self
            .actions
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_empty()
        {
            return true;
        }
        !self
            .errors
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
            .is_empty()
    }

    fn next_id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed) + 1
    }

    fn take_pending(&self) -> PendingDeeplinks {
        PendingDeeplinks {
            actions: drain(&self.actions),
            errors: drain(&self.errors),
        }
    }

    fn is_repeat_os_url(&self, url: &str) -> bool {
        let mut guard = self
            .recent_os_urls
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        let now = Instant::now();
        while let Some((_, at)) = guard.front() {
            if now.duration_since(*at) < OS_DEDUPE_WINDOW {
                break;
            }
            guard.pop_front();
        }
        if guard.iter().any(|(previous, _)| previous == url) {
            return true;
        }
        guard.push_back((url.to_string(), now));
        false
    }
}

pub fn handle_url(core: &Core, raw: &str, source: DeeplinkSource) {
    let state = core.deeplinks();
    if source == DeeplinkSource::Os && state.is_repeat_os_url(raw) {
        return;
    }

    match parse_deeplink_url(raw).and_then(validate_action) {
        Ok(action) => dispatch_action(core, action),
        Err(error) => {
            warn!("Rejected deeplink: {error}");
            dispatch_error(core, &error);
        }
    }
}

fn validate_action(action: DeeplinkAction) -> Result<DeeplinkAction, DeeplinkError> {
    if !Path::new(action.space_path()).is_dir() {
        return Err(DeeplinkError::SpaceNotFound);
    }
    if let DeeplinkAction::OpenNote { space, path } = &action {
        let abs = crate::paths::join_under(Path::new(space), Path::new(path))
            .map_err(|_| DeeplinkError::InvalidNotePath)?;
        if !crate::utils::is_markdown_path(&abs) {
            return Err(DeeplinkError::NoteNotMarkdown);
        }
        if !abs.is_file() {
            return Err(DeeplinkError::NoteNotFound);
        }
    }
    Ok(action)
}

pub(crate) fn validated_open_note(space: &Path, path: &str) -> Result<DeeplinkAction, String> {
    let path = parse::normalize_note_rel_path(path).map_err(|error| error.to_string())?;
    validate_action(DeeplinkAction::OpenNote {
        space: space.to_string_lossy().into_owned(),
        path,
    })
    .map_err(|error| error.to_string())
}

pub(crate) fn dispatch_action(core: &Core, action: DeeplinkAction) {
    let state = core.deeplinks();
    let event = DeeplinkEvent {
        id: state.next_id(),
        action,
    };
    push_bounded(&state.actions, event.clone());
    core.emit_to(MAIN_WINDOW_LABEL, event);
}

fn dispatch_error(core: &Core, error: &DeeplinkError) {
    let state = core.deeplinks();
    let payload = DeeplinkErrorPayload {
        id: state.next_id(),
        code: error.code(),
    };
    push_bounded(&state.errors, payload.clone());
    core.emit_to(MAIN_WINDOW_LABEL, payload);
}

pub fn deeplink_has_pending(core: &Core) -> bool {
    core.deeplinks().has_pending()
}

pub fn deeplink_take_pending(core: &Core) -> PendingDeeplinks {
    core.deeplinks().take_pending()
}

pub fn deeplink_open(core: &Core, url: &str) -> Result<(), String> {
    let trimmed = url.trim();
    if trimmed.is_empty() {
        return Err("empty deeplink".to_string());
    }
    handle_url(core, trimmed, DeeplinkSource::InApp);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::PathBuf;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_space() -> PathBuf {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let root = std::env::temp_dir().join(format!("glyph-deeplink-test-{nanos}"));
        fs::create_dir_all(&root).unwrap();
        root
    }

    fn open_note(space: &Path, path: &str) -> DeeplinkAction {
        DeeplinkAction::OpenNote {
            space: space.to_string_lossy().to_string(),
            path: path.to_string(),
        }
    }

    #[test]
    fn validate_action_checks_space_note_and_extension() {
        let root = temp_space();
        fs::write(root.join("a.md"), "hi").unwrap();
        fs::write(root.join("b.txt"), "x").unwrap();

        assert!(validate_action(open_note(&root, "a.md")).is_ok());
        assert_eq!(
            validate_action(open_note(&root, "missing.md")),
            Err(DeeplinkError::NoteNotFound)
        );
        assert_eq!(
            validate_action(open_note(&root, "b.txt")),
            Err(DeeplinkError::NoteNotMarkdown)
        );
        assert_eq!(
            validate_action(open_note(&root, "../a.md")),
            Err(DeeplinkError::InvalidNotePath)
        );
        assert_eq!(
            validate_action(DeeplinkAction::OpenSpace {
                space: root.join("nope").to_string_lossy().to_string(),
            }),
            Err(DeeplinkError::SpaceNotFound)
        );

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn pending_queue_is_bounded_and_drains_once() {
        let state = DeeplinkState::default();
        let root = temp_space();
        for _ in 0..MAX_PENDING + 4 {
            push_bounded(
                &state.actions,
                DeeplinkEvent {
                    id: state.next_id(),
                    action: DeeplinkAction::OpenSpace {
                        space: root.to_string_lossy().to_string(),
                    },
                },
            );
        }
        let taken = state.take_pending();
        assert_eq!(taken.actions.len(), MAX_PENDING);
        assert_eq!(taken.actions[0].id, 5);

        let remaining = state.take_pending();
        assert!(remaining.actions.is_empty());
        assert!(remaining.errors.is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn repeated_os_url_is_suppressed_within_the_window() {
        let state = DeeplinkState::default();
        assert!(!state.is_repeat_os_url("glyph://open/space?space=/tmp"));
        assert!(state.is_repeat_os_url("glyph://open/space?space=/tmp"));
        assert!(!state.is_repeat_os_url("glyph://open/space?space=/other"));
        assert!(state.is_repeat_os_url("glyph://open/space?space=/tmp"));
    }
}

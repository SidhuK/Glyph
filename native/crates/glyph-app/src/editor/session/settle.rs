use gpui::{AppContext as _, AsyncApp, WeakEntity};

use super::{NoteSession, SessionEvent, load::open, merge::merge, save::Settled};
use crate::editor::host::{HostResult, StoredText};

pub(super) async fn with_disk(
    session: &WeakEntity<NoteSession>,
    found: StoredText,
    cx: &mut AsyncApp,
) -> HostResult<Settled> {
    loop {
        let held = session.read_with(cx, |session, _| {
            let base = session.saved.text.clone();
            (session.mode, base, session.text(), session.revision)
        });
        let Ok((mode, base, ours, revision)) = held else {
            return Ok(Settled::Conflict(found));
        };
        if session
            .read_with(cx, |session, _| session.draft.is_rescued())
            .is_ok_and(|rescued| rescued)
        {
            return Ok(Settled::Merged);
        }
        let (ours, theirs) = (ours?, found.text.clone());
        let work = cx.background_spawn(async move {
            let merged = merge(&base, &ours, &theirs)?;
            Some(open(mode, &merged))
        });
        let Some(opened) = work.await else {
            return Ok(Settled::Conflict(found));
        };
        let opened = opened?;
        let adopted = session.update(cx, |session, cx| {
            let is_same = session.revision == revision && !session.draft.is_rescued();
            if is_same {
                session.saved = found.clone().into();
                session.is_gone = false;
                session.adopt(opened);
                session.changed_since_save = true;
                cx.emit(SessionEvent::Reloaded);
            }
            is_same
        });
        match adopted {
            Ok(false) => {}
            Ok(true) => return Ok(Settled::Merged),
            Err(_) => return Ok(Settled::Conflict(found)),
        }
    }
}

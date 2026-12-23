use gpui::{Context, Entity, Window};

use super::{edit::Part, panel::PropertiesPanel};
use crate::{app::saves_in, editor::NoteSession};

impl PropertiesPanel {
    pub fn follow(
        mut self,
        session: &Entity<NoteSession>,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let panel = cx.weak_entity();
        self.session = Some(session.downgrade());
        self._leaving = Some(saves_in(window, cx).register_typing(move |cx| {
            if let Some(panel) = panel.upgrade() {
                panel.update(cx, |panel, cx| panel.finish_typing(cx));
            }
        }));
        self
    }

    pub fn finish_typing(&mut self, cx: &mut Context<Self>) {
        let Some((row, part, typed)) = self.editing.as_ref().map(|editing| {
            let typed = editing.state.read(cx).value().to_string();
            (editing.row, editing.part, typed)
        }) else {
            return;
        };
        self.catch_up(cx);
        let written = match part {
            Part::Key => self.try_rename(row, typed.trim(), cx),
            Part::Tag => self.try_add_tag(row, &typed, cx),
            Part::Text => return,
        };
        let session = self.session.as_ref().and_then(|session| session.upgrade());
        let kept = written.and_then(|()| match session {
            Some(session) => {
                let block = self.block.clone();
                let set = session.update(cx, |session, cx| session.set_front_matter(block, cx));
                set.map_err(|error| error.to_string())
            }
            None => Ok(()),
        });
        if let Err(error) = kept {
            tracing::warn!(%error, "a property that was being typed is not valid");
        }
    }
}

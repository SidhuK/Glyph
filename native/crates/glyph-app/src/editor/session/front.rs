use glyph_core::notes::frontmatter::has_unclosed_frontmatter;
use gpui::{Context, SharedString};

use super::{NoteSession, SaveState, SessionEvent, load::open};
use crate::{editor::text::FrontMatter, t};

impl NoteSession {
    pub fn front_matter(&self) -> &FrontMatter {
        &self.front
    }

    pub fn front_block(&self) -> Result<String, String> {
        if self.mode.is_raw() {
            let text = self.text()?;
            return Ok(FrontMatter::split(&text).0.block);
        }
        Ok(self.front.block.clone())
    }

    pub fn can_hold_front_matter(&self) -> Result<(), SharedString> {
        if self.front_block()?.is_empty() && has_unclosed_frontmatter(&self.body()?) {
            return Err(t!("editor:properties.unclosed"));
        }
        Ok(())
    }

    pub fn set_front_matter(
        &mut self,
        block: String,
        cx: &mut Context<Self>,
    ) -> Result<(), SharedString> {
        if self.front_block()? == block {
            return Ok(());
        }
        match &self.state {
            SaveState::Unreadable(error) if !self.is_loaded() => return Err(error.clone().into()),
            _ if !self.is_loaded() => return Err(t!("editor:note.unreadable")),
            _ => {}
        }
        self.can_hold_front_matter()?;
        if self.mode.is_raw() {
            let text = self.text()?;
            let (mut front, body) = FrontMatter::split(&text);
            front.block = block;
            self.adopt(open(self.mode, &front.join(body))?);
            self.touched(cx);
            cx.emit(SessionEvent::Reloaded);
            return Ok(());
        }
        self.front.block = block;
        self.touched(cx);
        cx.emit(SessionEvent::FrontMatterChanged);
        Ok(())
    }
}

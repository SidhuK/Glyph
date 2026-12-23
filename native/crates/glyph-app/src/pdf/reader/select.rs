use std::sync::Arc;

use glyph_core::workspace::links::pdf_page_link;
use gpui::{ClipboardItem, Context, MouseDownEvent, Window};

use super::{Reader, pointer::Press};
use crate::{
    pdf::{
        engine::PageText,
        selection::{Mark, Selection},
    },
    t,
    ui::Toast,
};

impl Reader {
    pub(super) fn start_selecting(&mut self, event: &MouseDownEvent, page: usize, at: [f32; 2]) {
        let Some(text) = self.text(page) else { return };
        let mark = |letter| Mark { page, letter };
        let ends = match event.click_count {
            1 => {
                let head = text.mark_at(at);
                (head, head)
            }
            2 => text.word_at(at),
            _ => text.line_at(at),
        };
        let kept = self.selection.filter(|_| event.modifiers.shift);
        self.selection = Some(match kept {
            Some(kept) => Selection {
                anchor: kept.anchor,
                head: mark(ends.1),
            },
            None => Selection {
                anchor: mark(ends.0),
                head: mark(ends.1),
            },
        });
        if event.click_count == 1 {
            self.press = Some(Press::Selecting);
        }
    }

    pub(super) fn select_to(&mut self, page: usize, at: [f32; 2]) {
        let Some(text) = self.text(page) else { return };
        let head = Mark {
            page,
            letter: text.mark_at(at),
        };
        if let Some(selection) = &mut self.selection {
            selection.head = head;
        }
    }

    pub(super) fn select_all(&mut self, cx: &mut Context<Self>) {
        self.selection = Some(Selection {
            anchor: Mark { page: 0, letter: 0 },
            head: Mark {
                page: self.shapes.len() - 1,
                letter: usize::MAX,
            },
        });
        cx.notify();
    }

    pub(super) fn copy(&mut self, cx: &mut Context<Self>) {
        let Some(selection) = self.selection.filter(|selection| !selection.is_empty()) else {
            return;
        };
        let (start, end) = selection.ends();
        let pages: Vec<_> = (start.page..=end.page)
            .map(|page| match self.text(page).cloned() {
                Some(text) => (page, Ok(text)),
                None => (page, Err(self.engine.read(page))),
            })
            .collect();
        self.copying = Some(cx.spawn(async move |_, cx| {
            let mut copied: Vec<String> = Vec::new();
            for (page, text) in pages {
                let text: Arc<PageText> = match text {
                    Ok(text) => text,
                    Err(coming) => coming.await.unwrap_or_else(|error| {
                        tracing::warn!(page, %error, "the text of a PDF page was not copied");
                        Arc::default()
                    }),
                };
                if let Some((from, to)) = selection.on(page) {
                    copied.push(text.slice(from, to).to_owned());
                }
            }
            cx.update(|cx| cx.write_to_clipboard(ClipboardItem::new_string(copied.join("\n"))));
        }));
    }

    pub(super) fn copy_page_link(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let page = self.current_page() + 1;
        let link = pdf_page_link(&self.path, page as u32);
        cx.write_to_clipboard(ClipboardItem::new_string(link));
        Toast::success(t!("pdf.pageLinkCopied", page = page)).show(window, cx);
    }
}

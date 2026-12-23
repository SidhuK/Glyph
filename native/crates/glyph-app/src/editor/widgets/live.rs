#[cfg(target_os = "macos")]
pub use shown::LivePreviews;
#[cfg(not(target_os = "macos"))]
pub use words::LivePreviews;

#[cfg(target_os = "macos")]
mod shown {
    use std::{cell::RefCell, collections::HashMap, rc::Rc};

    use gpui::{
        AnyElement, App, Entity, IntoElement as _, Pixels, SharedString, Subscription, Window,
    };

    use crate::editor::{previews::LivePage, widgets::Frame};

    const KEPT: usize = 24;

    type Key = (SharedString, usize);

    struct Held {
        page: Entity<LivePage>,
        height: Pixels,
        _events: Subscription,
    }

    #[derive(Clone, Default)]
    pub struct LivePreviews(Rc<RefCell<HashMap<Key, Held>>>);

    impl LivePreviews {
        pub fn height(&self, source: &str) -> Option<Pixels> {
            let key = (SharedString::from(source.to_owned()), 0);
            self.0.borrow().get(&key).map(|held| held.height)
        }

        pub fn view(
            &self,
            source: &str,
            twin: usize,
            frame: &Frame<'_>,
            window: &mut Window,
            cx: &mut App,
        ) -> Option<AnyElement> {
            let key = (SharedString::from(source.to_owned()), twin);
            let known = self.0.borrow().get(&key).map(|held| held.page.clone());
            let page = match known {
                Some(page) => page,
                None => self.open(key, frame, window, cx)?,
            };
            page.update(cx, |page, cx| page.follow(&frame.facts.theme, cx));
            Some(page.into_any_element())
        }

        fn open(
            &self,
            key: Key,
            frame: &Frame<'_>,
            window: &mut Window,
            cx: &mut App,
        ) -> Option<Entity<LivePage>> {
            let page = match LivePage::open(key.0.clone(), window, cx) {
                Ok(page) => page,
                Err(error) => {
                    tracing::error!(%error, "an embedded page cannot be shown");
                    return None;
                }
            };
            let (pages, resized) = (self.clone(), key.clone());
            let note = frame.note.downgrade();
            let events = cx.subscribe(&page, move |page, _, cx| {
                let height = page.read(cx).height();
                if let Some(held) = pages.0.borrow_mut().get_mut(&resized) {
                    held.height = height;
                }
                note.update(cx, |note, cx| note.refresh_presentation(cx))
                    .ok();
            });
            let held = Held {
                height: page.read(cx).height(),
                page: page.clone(),
                _events: events,
            };
            let mut pages = self.0.borrow_mut();
            if pages.len() >= KEPT {
                pages.clear();
            }
            pages.insert(key, held);
            Some(page)
        }
    }
}

#[cfg(not(target_os = "macos"))]
mod words {
    use gpui::{AnyElement, App, Pixels, Window};

    use crate::editor::widgets::Frame;

    #[derive(Clone, Default)]
    pub struct LivePreviews;

    impl LivePreviews {
        pub fn height(&self, _: &str) -> Option<Pixels> {
            None
        }

        pub fn view(
            &self,
            _: &str,
            _: usize,
            _: &Frame<'_>,
            _: &mut Window,
            _: &mut App,
        ) -> Option<AnyElement> {
            None
        }
    }
}

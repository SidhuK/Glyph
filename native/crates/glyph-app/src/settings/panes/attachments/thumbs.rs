use std::{collections::HashMap, path::Path, sync::Arc};

use gpui::{App, AppContext as _, Context, ImageSource, RenderImage, Task};

use crate::databases::read_picture;

pub(super) const SIZE: f32 = 36.;
const KEPT: usize = 400;

enum Thumb {
    Reading { _task: Task<()> },
    Ready(Arc<RenderImage>),
    Unreadable,
}

#[derive(Default)]
pub(super) struct Thumbs(HashMap<Arc<Path>, Thumb>);

fn is_drawing(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("svg"))
}

impl Thumbs {
    pub fn release(&mut self, cx: &mut App) {
        for (_, thumb) in self.0.drain() {
            if let Thumb::Ready(image) = thumb {
                cx.drop_image(image, None);
            }
        }
    }

    pub fn picture(&mut self, path: Arc<Path>, cx: &mut Context<Self>) -> Option<ImageSource> {
        if is_drawing(&path) {
            return Some(path.into());
        }
        match self.0.get(&path) {
            Some(Thumb::Ready(image)) => return Some(image.clone().into()),
            Some(_) => return None,
            None if self.0.len() >= KEPT => self.release(cx),
            None => {}
        }
        let file = path.clone();
        let read = cx.background_spawn(async move { read_picture(&file, (SIZE, SIZE)) });
        let read_path = path.clone();
        let task = cx.spawn(async move |thumbs, cx| {
            let thumb = match read.await {
                Ok(image) => Thumb::Ready(Arc::new(image)),
                Err(error) => {
                    tracing::debug!(%error, "an attachment has no preview");
                    Thumb::Unreadable
                }
            };
            let shown = thumbs.update(cx, |thumbs, cx| {
                thumbs.0.insert(read_path, thumb);
                cx.notify();
            });
            if let Err(error) = shown {
                tracing::debug!(%error, "attachments closed before a preview was read");
            }
        });
        self.0.insert(path, Thumb::Reading { _task: task });
        None
    }
}

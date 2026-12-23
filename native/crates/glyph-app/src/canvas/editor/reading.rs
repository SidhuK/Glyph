use std::{collections::HashMap, time::Duration};

use futures::{FutureExt as _, channel::oneshot, select_biased};
use gpui::{Context, Task};

use super::{document::Canvas, messages::HostMessage};
use crate::t;

const PATIENCE: Duration = Duration::from_secs(10);

#[derive(Default)]
pub struct Reads {
    last: u32,
    waiting: HashMap<u32, oneshot::Sender<Option<String>>>,
}

impl Canvas {
    pub(super) fn read_page(&mut self, cx: &mut Context<Self>) -> Task<Result<String, String>> {
        self.reads.last += 1;
        let id = self.reads.last;
        let (answer, answered) = oneshot::channel();
        self.reads.waiting.insert(id, answer);
        self.surface.send(&HostMessage::Read { id });
        let mut late = cx.background_executor().timer(PATIENCE).fuse();
        cx.spawn(async move |this, cx| {
            let answer = select_biased! {
                answer = answered.fuse() => answer.ok().flatten(),
                () = late => None,
            };
            this.update(cx, |canvas, _| canvas.reads.waiting.remove(&id))
                .ok();
            answer.ok_or_else(|| t!("canvas.noAnswer").to_string())
        })
    }

    pub(super) fn answered(&mut self, id: u32, text: Option<String>) {
        if let Some(waiting) = self.reads.waiting.remove(&id) {
            drop(waiting.send(text));
        }
    }

    pub(super) fn stop_waiting(&mut self) {
        self.reads.waiting.clear();
    }
}

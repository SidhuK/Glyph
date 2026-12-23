use futures::{
    StreamExt as _,
    channel::{
        mpsc::{UnboundedSender, unbounded},
        oneshot::{Receiver, channel},
    },
};
use glyph_core::{Core, diagnostics::contained};
use gpui::App;

use super::SpaceAccess;

type Job = Box<dyn FnOnce(&Core, &str) + Send>;

#[derive(Clone)]
pub struct Writer(UnboundedSender<Job>);

impl Writer {
    pub fn start(access: SpaceAccess, cx: &App) -> Self {
        let (sender, mut jobs) = unbounded::<Job>();
        cx.background_executor()
            .spawn(async move {
                while let Some(job) = jobs.next().await {
                    let done = contained(|| job(&access.core, &access.window));
                    if done.is_err() {
                        tracing::error!("a change of a view stopped, and the next ones go on");
                    }
                }
            })
            .detach();
        Self(sender)
    }

    pub fn run<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Core, &str) -> T + Send + 'static,
    ) -> Receiver<T> {
        let (sender, receiver) = channel();
        self.queue(Box::new(move |core, window| {
            if sender.send(work(core, window)).is_err() {
                tracing::debug!("a view closed before its change was written");
            }
        }));
        receiver
    }

    pub fn read<T: Send + 'static>(
        &self,
        work: impl FnOnce(&Core, &str) -> T + Send + 'static,
    ) -> Receiver<T> {
        let (sender, receiver) = channel();
        self.queue(Box::new(move |core, window| {
            if !sender.is_canceled() && sender.send(work(core, window)).is_err() {
                tracing::debug!("a view moved on before it was read");
            }
        }));
        receiver
    }

    fn queue(&self, job: Job) {
        if self.0.unbounded_send(job).is_err() {
            tracing::error!("the writer of a view stopped");
        }
    }
}

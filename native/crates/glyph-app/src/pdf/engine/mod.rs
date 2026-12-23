mod letters;
mod picture;
#[cfg(test)]
mod tests;
mod worker;

use std::{
    sync::{Arc, mpsc},
    thread,
};

use futures::channel::oneshot;
use glyph_core::api::{NoteChange, PdfLink, PdfLock, PdfNote};
use gpui::RenderImage;

pub use letters::{Letter, PageText};
use worker::Worker;

const STACK: usize = 32 << 20;
const STOPPED: &str = "the PDF could not be drawn";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PageShape {
    pub width: f32,
    pub height: f32,
    pub rotation: i64,
    to_paper: [f64; 6],
}

impl PageShape {
    fn moved([x, y]: [f32; 2], [a, b, c, d, e, f]: [f64; 6]) -> [f32; 2] {
        let (x, y) = (f64::from(x), f64::from(y));
        [a * x + c * y + e, b * x + d * y + f].map(|value| value as f32)
    }

    pub fn to_paper(&self, point: [f32; 2]) -> [f32; 2] {
        Self::moved(point, self.to_paper)
    }

    pub fn to_page(&self, [x, y]: [f32; 2]) -> [f32; 2] {
        let [a, b, c, d, e, f] = self.to_paper;
        let size = a * d - b * c;
        let (x, y) = (f64::from(x) - e, f64::from(y) - f);
        [(d * x - c * y) / size, (a * y - b * x) / size].map(|value| value as f32)
    }

    pub fn rect_on_page(&self, [left, bottom, right, top]: [f32; 4]) -> [f32; 4] {
        between(self.to_page([left, bottom]), self.to_page([right, top]))
    }

    pub fn rect_on_paper(&self, [left, top, right, bottom]: [f32; 4]) -> [f32; 4] {
        between(self.to_paper([left, top]), self.to_paper([right, bottom]))
    }
}

pub fn between([a, b]: [f32; 2], [c, d]: [f32; 2]) -> [f32; 4] {
    [a.min(c), b.min(d), a.max(c), b.max(d)]
}

pub struct Opened {
    pub engine: Engine,
    pub pages: Vec<PageShape>,
    pub notes: Vec<PdfNote>,
    pub links: Vec<PdfLink>,
    pub lock: Option<PdfLock>,
}

type Reply<T> = oneshot::Sender<T>;

enum Job {
    Draw {
        page: usize,
        scale: f32,
        reply: Reply<Result<Arc<RenderImage>, String>>,
    },
    Read {
        page: usize,
        reply: Reply<Result<Arc<PageText>, String>>,
    },
    Change {
        changes: Vec<NoteChange>,
        reply: Reply<Result<(), String>>,
    },
    Bytes {
        reply: Reply<Result<Arc<Vec<u8>>, String>>,
    },
}

#[derive(Clone)]
pub struct Engine {
    jobs: mpsc::Sender<Job>,
}

pub async fn open(bytes: Vec<u8>) -> Result<Opened, String> {
    let (jobs, waiting) = mpsc::channel();
    let (reply, opened) = oneshot::channel();
    thread::Builder::new()
        .name("pdf".into())
        .stack_size(STACK)
        .spawn(move || Worker::open(Arc::new(bytes), waiting, reply))
        .map_err(|error| error.to_string())?;
    let opened = opened.await.map_err(|_| STOPPED.to_owned())??;
    Ok(Opened {
        engine: Engine { jobs },
        pages: opened.pages,
        notes: opened.notes,
        links: opened.links,
        lock: opened.lock,
    })
}

impl Engine {
    fn send<T: Send + 'static>(
        &self,
        job: Job,
        answer: oneshot::Receiver<Result<T, String>>,
    ) -> impl Future<Output = Result<T, String>> + use<T> {
        let sent = self.jobs.send(job);
        async move {
            sent.map_err(|_| STOPPED.to_owned())?;
            answer.await.map_err(|_| STOPPED.to_owned())?
        }
    }

    pub fn draw(
        &self,
        page: usize,
        scale: f32,
    ) -> impl Future<Output = Result<Arc<RenderImage>, String>> + use<> {
        let (reply, answer) = oneshot::channel();
        self.send(Job::Draw { page, scale, reply }, answer)
    }

    pub fn read(&self, page: usize) -> impl Future<Output = Result<Arc<PageText>, String>> + use<> {
        let (reply, answer) = oneshot::channel();
        self.send(Job::Read { page, reply }, answer)
    }

    pub fn change(
        &self,
        changes: Vec<NoteChange>,
    ) -> impl Future<Output = Result<(), String>> + use<> {
        let (reply, answer) = oneshot::channel();
        self.send(Job::Change { changes, reply }, answer)
    }

    pub fn bytes(&self) -> impl Future<Output = Result<Arc<Vec<u8>>, String>> + use<> {
        let (reply, answer) = oneshot::channel();
        self.send(Job::Bytes { reply }, answer)
    }
}

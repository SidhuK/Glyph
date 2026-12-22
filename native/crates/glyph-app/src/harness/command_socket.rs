use std::{
    io::{BufRead as _, BufReader, Write as _},
    os::unix::net::{UnixListener, UnixStream},
    path::Path,
    thread,
    time::Duration,
};

use anyhow::{Context as _, Result};
use gpui::App;

use super::requests::answer;

const POLL_INTERVAL: Duration = Duration::from_millis(20);

struct Request {
    line: String,
    reply: std::sync::mpsc::Sender<String>,
}

pub fn listen(path: &Path, cx: &mut App) -> Result<()> {
    let listener = UnixListener::bind(path)
        .with_context(|| format!("bind the command socket {}", path.display()))?;
    let (sender, receiver) = std::sync::mpsc::channel::<Request>();
    thread::spawn(move || {
        for stream in listener.incoming() {
            match stream {
                Ok(stream) => {
                    let sender = sender.clone();
                    thread::spawn(move || report(serve(stream, &sender)));
                }
                Err(error) => tracing::error!(%error, "command socket connection failed"),
            }
        }
    });
    cx.spawn(async move |cx| {
        loop {
            while let Ok(request) = receiver.try_recv() {
                let reply = cx.update(|cx| answer(&request.line, cx));
                if request.reply.send(reply).is_err() {
                    tracing::warn!("a command socket client left before its reply");
                }
            }
            cx.background_executor().timer(POLL_INTERVAL).await;
        }
    })
    .detach();
    Ok(())
}

fn report(result: Result<()>) {
    if let Err(error) = result {
        tracing::error!(%error, "command socket client failed");
    }
}

fn serve(stream: UnixStream, requests: &std::sync::mpsc::Sender<Request>) -> Result<()> {
    let mut writer = stream.try_clone()?;
    for line in BufReader::new(stream).lines() {
        let line = line?.trim().to_owned();
        if line.is_empty() {
            continue;
        }
        let (reply, answer) = std::sync::mpsc::channel();
        requests.send(Request { line, reply })?;
        writeln!(writer, "{}", answer.recv()?)?;
    }
    Ok(())
}

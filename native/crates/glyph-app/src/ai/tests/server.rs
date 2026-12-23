use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{TcpListener, TcpStream},
    sync::mpsc::{Receiver, Sender, channel},
    time::Duration,
};

const HOLD: Duration = Duration::from_secs(20);

#[derive(Clone, Copy)]
enum Ending {
    Done,
    Waits,
    Breaks,
    Reports(&'static str),
}

pub struct Server {
    pub address: String,
    pub requests: Receiver<String>,
}

fn request_text(stream: &TcpStream) -> Option<String> {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    let mut request = String::new();
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
        request.push_str(&line);
        let line = line.trim().to_lowercase();
        if let Some(value) = line.strip_prefix("content-length:") {
            length = value.trim().parse().unwrap();
        }
        if line.is_empty() {
            break;
        }
    }
    let mut body = vec![0; length];
    reader.read_exact(&mut body).unwrap();
    request.push_str(std::str::from_utf8(&body).unwrap());
    (length > 0).then_some(request)
}

fn answer(mut stream: TcpStream, words: &[&str], ending: Ending, seen: &Sender<String>) {
    let Some(request) = request_text(&stream) else {
        return;
    };
    if seen.send(request).is_err() {
        return;
    }
    let length = match ending {
        Ending::Breaks => "content-length: 100000\r\n",
        Ending::Done | Ending::Waits | Ending::Reports(_) => "",
    };
    write!(
        stream,
        "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\n{length}connection: close\r\n\r\n"
    )
    .unwrap();
    for word in words {
        let chunk = serde_json::json!({
            "id": "1",
            "object": "chat.completion.chunk",
            "model": "fake",
            "choices": [{"index": 0, "delta": {"role": "assistant", "content": word}}],
        });
        write!(stream, "data: {chunk}\n\n").unwrap();
        stream.flush().unwrap();
    }
    match ending {
        Ending::Done => stream.write_all(b"data: [DONE]\n\n").unwrap(),
        Ending::Waits => std::thread::sleep(HOLD),
        Ending::Breaks => {}
        Ending::Reports(message) => {
            let error = serde_json::json!({"error": {"message": message, "type": "server_error"}});
            write!(stream, "data: {error}\n\n").unwrap();
        }
    }
}

pub fn serve(words: &'static [&'static str], ends: bool) -> Server {
    start(words, if ends { Ending::Done } else { Ending::Waits })
}

pub fn serve_broken(words: &'static [&'static str]) -> Server {
    start(words, Ending::Breaks)
}

pub fn serve_failing(words: &'static [&'static str], message: &'static str) -> Server {
    start(words, Ending::Reports(message))
}

fn start(words: &'static [&'static str], ending: Ending) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let (sender, requests) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let sender = sender.clone();
            std::thread::spawn(move || answer(stream.unwrap(), words, ending, &sender));
        }
    });
    Server { address, requests }
}

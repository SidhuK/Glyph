use std::{
    io::{BufRead as _, BufReader, Read as _, Write as _},
    net::{TcpListener, TcpStream},
    sync::mpsc::{Receiver, Sender, channel},
    time::Duration,
};

const HOLD: Duration = Duration::from_secs(20);

pub struct Server {
    pub address: String,
    pub requests: Receiver<String>,
}

fn request_body(stream: &TcpStream) -> String {
    let mut reader = BufReader::new(stream);
    let mut length = 0;
    loop {
        let mut line = String::new();
        reader.read_line(&mut line).unwrap();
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
    String::from_utf8(body).unwrap()
}

fn answer(mut stream: TcpStream, words: &[&str], ends: bool, seen: &Sender<String>) {
    let body = request_body(&stream);
    if body.is_empty() {
        return;
    }
    seen.send(body).unwrap();
    let head = "HTTP/1.1 200 OK\r\ncontent-type: text/event-stream\r\nconnection: close\r\n\r\n";
    stream.write_all(head.as_bytes()).unwrap();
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
    if ends {
        stream.write_all(b"data: [DONE]\n\n").unwrap();
    } else {
        std::thread::sleep(HOLD);
    }
}

pub fn serve(words: &'static [&'static str], ends: bool) -> Server {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = format!("http://{}/v1", listener.local_addr().unwrap());
    let (sender, requests) = channel();
    std::thread::spawn(move || {
        for stream in listener.incoming() {
            let sender = sender.clone();
            std::thread::spawn(move || answer(stream.unwrap(), words, ends, &sender));
        }
    });
    Server { address, requests }
}

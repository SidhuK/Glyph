use bytes::Bytes;
use futures_util::{stream, StreamExt};
use reqwest::multipart::Form;
use rig::http_client::{
    sse::BoxedStream, Error, HttpClientExt, LazyBody, Request, Response, Result, StreamingResponse,
};
use serde_json::Value;

#[derive(Clone, Debug, Default)]
pub struct ProviderHttp(pub reqwest::Client);

#[derive(Debug, thiserror::Error)]
#[error("{0}")]
struct ProviderFailure(String);

#[derive(Default)]
struct Lines {
    unfinished: Vec<u8>,
    is_over: bool,
}

fn failure_message(error: &Value) -> Option<String> {
    match error {
        Value::Null => None,
        Value::String(message) => Some(message.clone()),
        error => {
            let message = error.get("message").and_then(Value::as_str);
            Some(message.map_or_else(|| error.to_string(), str::to_string))
        }
    }
}

fn reported_failure(line: &[u8]) -> Option<String> {
    let line = std::str::from_utf8(line).ok()?.trim();
    let data = line.strip_prefix("data:").unwrap_or(line).trim_start();
    if !data.starts_with('{') || !data.contains("\"error\"") {
        return None;
    }
    let value: Value = serde_json::from_str(data).ok()?;
    failure_message(value.get("error")?)
}

impl Lines {
    fn whole(&mut self, chunk: &[u8]) -> Vec<Result<Bytes>> {
        self.unfinished.extend_from_slice(chunk);
        let Some(end) = self.unfinished.iter().rposition(|byte| *byte == b'\n') else {
            return Vec::new();
        };
        let rest = self.unfinished.split_off(end + 1);
        let whole = std::mem::replace(&mut self.unfinished, rest);
        self.checked(whole)
    }

    fn last(&mut self) -> Vec<Result<Bytes>> {
        let last = std::mem::take(&mut self.unfinished);
        if last.is_empty() {
            return Vec::new();
        }
        self.checked(last)
    }

    fn checked(&mut self, whole: Vec<u8>) -> Vec<Result<Bytes>> {
        let mut before = 0;
        for line in whole.split_inclusive(|byte| *byte == b'\n') {
            if let Some(message) = reported_failure(line) {
                self.is_over = true;
                return vec![
                    Ok(Bytes::copy_from_slice(&whole[..before])),
                    Err(Error::Instance(Box::new(ProviderFailure(message)))),
                ];
            }
            before += line.len();
        }
        vec![Ok(whole.into())]
    }
}

fn watched(body: BoxedStream) -> BoxedStream {
    let parts = stream::unfold((body, Lines::default()), |(mut body, mut lines)| async {
        if lines.is_over {
            return None;
        }
        let parts = match body.next().await {
            Some(Ok(chunk)) => lines.whole(&chunk),
            Some(Err(error)) => {
                lines.is_over = true;
                vec![Err(error)]
            }
            None => {
                let last = lines.last();
                lines.is_over = true;
                last
            }
        };
        Some((stream::iter(parts), (body, lines)))
    });
    Box::pin(parts.flatten())
}

impl HttpClientExt for ProviderHttp {
    fn send<T, U>(
        &self,
        request: Request<T>,
    ) -> impl std::future::Future<Output = Result<Response<LazyBody<U>>>> + Send + 'static
    where
        T: Into<Bytes> + Send,
        U: From<Bytes> + Send + 'static,
    {
        HttpClientExt::send(&self.0, request)
    }

    fn send_multipart<U>(
        &self,
        request: Request<Form>,
    ) -> impl std::future::Future<Output = Result<Response<LazyBody<U>>>> + Send + 'static
    where
        U: From<Bytes> + Send + 'static,
    {
        HttpClientExt::send_multipart(&self.0, request)
    }

    fn send_streaming<T>(
        &self,
        request: Request<T>,
    ) -> impl std::future::Future<Output = Result<StreamingResponse<BoxedStream>>> + Send
    where
        T: Into<Bytes>,
    {
        let response = HttpClientExt::send_streaming(&self.0, request);
        async move { response.await.map(|response| response.map(watched)) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    async fn read(chunks: &[&str]) -> (String, Option<String>) {
        let chunks: Vec<_> = chunks
            .iter()
            .map(|chunk| Ok(Bytes::copy_from_slice(chunk.as_bytes())))
            .collect();
        let mut body = watched(Box::pin(stream::iter(chunks)));
        let mut text = String::new();
        while let Some(part) = body.next().await {
            match part {
                Ok(bytes) => text.push_str(std::str::from_utf8(&bytes).unwrap()),
                Err(error) => return (text, Some(error.to_string())),
            }
        }
        (text, None)
    }

    #[tokio::test]
    async fn an_error_between_words_ends_the_answer() {
        let answer = "data: {\"choices\":[{\"delta\":{\"content\":\"One\"}}]}\n\n";
        let error = "data: {\"error\":{\"message\":\"Out of memory\"},\"choices\":[]}\n\n";
        let (first, second) = error.split_at(20);
        let read = read(&[&format!("{answer}{first}"), second, answer]).await;
        assert_eq!(
            read,
            (
                answer.to_string(),
                Some("Http client error: Out of memory".to_string())
            )
        );
    }

    #[tokio::test]
    async fn words_about_errors_are_an_answer() {
        let quoted = "data: {\"error\":null,\"choices\":[{\"delta\":{\"content\":\"{\\\"error\\\":1}\"}}]}\n\nend";
        assert_eq!(read(&[quoted]).await, (quoted.to_string(), None));
    }

    #[tokio::test]
    async fn a_letter_is_not_cut_in_two() {
        let line = "data: é\n".as_bytes();
        let halves = [
            Bytes::copy_from_slice(&line[..7]),
            Bytes::copy_from_slice(&line[7..]),
        ];
        let body = Box::pin(stream::iter(halves.map(Ok)));
        let parts: Vec<_> = watched(body).map(|part| part.unwrap()).collect().await;
        assert_eq!(parts, [Bytes::copy_from_slice(line)]);
    }
}

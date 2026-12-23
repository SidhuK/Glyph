use std::time::Duration;

use base64::{Engine as _, prelude::BASE64_STANDARD};
use futures::executor::block_on;
use glyph_core::{
    Core,
    net::{client_builder, validate_url_host},
};
use reqwest::{
    header::{CONTENT_TYPE, HeaderMap, LOCATION},
    redirect::Policy,
};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;
const UNNAMED_BYTES: [&str; 2] = ["application/octet-stream", "binary/octet-stream"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Reach {
    #[default]
    Public,
    #[cfg(test)]
    Anywhere,
}

enum Hop {
    Picture(Vec<u8>),
    Moved(Url),
}

fn may_be_picture(headers: &HeaderMap) -> bool {
    let kind = headers.get(CONTENT_TYPE).map(|kind| kind.to_str());
    let Some(kind) = kind else {
        return true;
    };
    kind.is_ok_and(|kind| {
        let kind = kind.split(';').next().unwrap_or(kind).trim();
        let kind = kind.to_ascii_lowercase();
        kind.starts_with("image/") || UNNAMED_BYTES.contains(&kind.as_str())
    })
}

async fn hop(url: Url, is_open: bool) -> Result<Hop, String> {
    let described = |error: reqwest::Error| error.to_string();
    let client = client_builder(is_open)
        .timeout(TIMEOUT)
        .redirect(Policy::none())
        .build()
        .map_err(described)?;
    let mut response = client.get(url.clone()).send().await.map_err(described)?;
    if response.status().is_redirection() {
        let location = response.headers().get(LOCATION);
        let location = location.and_then(|value| value.to_str().ok());
        let location = location.ok_or("the image moved without saying where")?;
        let next = url.join(location).map_err(|error| error.to_string())?;
        return Ok(Hop::Moved(next));
    }
    response.error_for_status_ref().map_err(described)?;
    if !may_be_picture(response.headers()) {
        return Err("the address does not hold an image".into());
    }
    if response.content_length() > Some(MAX_BYTES as u64) {
        return Err("the image is too large".into());
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(described)? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err("the image is too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Hop::Picture(bytes))
}

pub async fn picture_at(core: Core, address: String, reach: Reach) -> Result<Vec<u8>, String> {
    let mut url = Url::parse(&address).map_err(|error| error.to_string())?;
    let is_open = reach != Reach::Public;
    for _ in 0..=MAX_REDIRECTS {
        let target = url.clone();
        core.run_blocking(move || validate_url_host(&target, is_open))
            .await?;
        match core.run(hop(url, is_open)).await? {
            Hop::Picture(bytes) => return Ok(bytes),
            Hop::Moved(next) => url = next,
        }
    }
    Err("the image moved too many times".into())
}

pub fn fetch_picture(core: &Core, address: &str) -> Result<Vec<u8>, String> {
    block_on(picture_at(core.clone(), address.into(), Reach::Public))
}

pub fn is_remote(source: &str) -> bool {
    ["http://", "https://", "//"].iter().any(|scheme| {
        source
            .get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

pub fn inline_picture(data: &str) -> Result<Vec<u8>, String> {
    let (kind, body) = data.split_once(',').ok_or("the image has no data")?;
    if kind.ends_with(";base64") {
        return BASE64_STANDARD
            .decode(body)
            .map_err(|error| error.to_string());
    }
    let decoded = percent_encoding::percent_decode_str(body);
    Ok(decoded.collect())
}

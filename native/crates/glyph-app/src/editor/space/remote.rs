use std::time::Duration;

use futures::executor::block_on;
use glyph_core::{Core, net::validate_url_host};
use reqwest::{Client, header::LOCATION, redirect::Policy};
use url::Url;

const TIMEOUT: Duration = Duration::from_secs(20);
const MAX_BYTES: usize = 32 * 1024 * 1024;
const MAX_REDIRECTS: usize = 5;

enum Hop {
    Picture(Vec<u8>),
    Moved(Url),
}

async fn hop(url: Url) -> Result<Hop, String> {
    let described = |error: reqwest::Error| error.to_string();
    let client = Client::builder()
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
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(described)? {
        if bytes.len() + chunk.len() > MAX_BYTES {
            return Err("the image is too large".into());
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(Hop::Picture(bytes))
}

pub fn fetch_picture(core: &Core, address: &str) -> Result<Vec<u8>, String> {
    let mut url = Url::parse(address).map_err(|error| error.to_string())?;
    for _ in 0..=MAX_REDIRECTS {
        validate_url_host(&url, false)?;
        match block_on(core.run(hop(url)))? {
            Hop::Picture(bytes) => return Ok(bytes),
            Hop::Moved(next) => url = next,
        }
    }
    Err("the image moved too many times".into())
}

pub fn is_remote(source: &str) -> bool {
    ["http://", "https://", "//"].iter().any(|scheme| {
        source
            .get(..scheme.len())
            .is_some_and(|start| start.eq_ignore_ascii_case(scheme))
    })
}

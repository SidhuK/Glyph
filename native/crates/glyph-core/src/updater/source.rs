use std::time::Duration;

use futures_util::StreamExt;
use reqwest::header::ACCEPT;
use reqwest::{Client, StatusCode};

use super::archive::LARGEST_DOWNLOAD;
use super::manifest::{platform_names, ReleaseManifest};
use super::signature::verify;
use super::{AvailableUpdate, ReadyUpdate};
use crate::settings::options::ReleaseChannel;

const PUBLIC_KEY: &str = "dW50cnVzdGVkIGNvbW1lbnQ6IG1pbmlzaWduIHB1YmxpYyBrZXk6IEUzMDlDQjRBQkM2ODYzMEMKUldRTVkyaThTc3NKNHpsV1pzbXpnMFZPSXFKdnhWU082eFpjYU1nVlRWZjhuRVpQZXl5ekF6cGoK";
const CONNECT_TIMEOUT: Duration = Duration::from_secs(20);
const READ_TIMEOUT: Duration = Duration::from_secs(60);

#[derive(Clone, Debug)]
pub struct UpdateSource {
    pub endpoint: String,
    pub public_key: String,
    pub platforms: Vec<String>,
}

fn client() -> Result<Client, String> {
    Client::builder()
        .user_agent("glyph-updater")
        .connect_timeout(CONNECT_TIMEOUT)
        .read_timeout(READ_TIMEOUT)
        .build()
        .map_err(|error| error.to_string())
}

impl UpdateSource {
    pub fn for_channel(channel: ReleaseChannel) -> Self {
        Self {
            endpoint: channel.endpoint().to_string(),
            public_key: PUBLIC_KEY.to_string(),
            platforms: platform_names().to_vec(),
        }
    }

    pub async fn check(&self, current_version: &str) -> Result<Option<AvailableUpdate>, String> {
        let response = client()?
            .get(&self.endpoint)
            .header(ACCEPT, "application/json")
            .send()
            .await
            .and_then(|response| response.error_for_status())
            .map_err(|error| error.to_string())?;
        if response.status() == StatusCode::NO_CONTENT {
            return Ok(None);
        }
        let manifest: ReleaseManifest = response.json().await.map_err(|error| error.to_string())?;
        manifest.newer_than(current_version, &self.platforms)
    }

    pub async fn download(&self, update: AvailableUpdate) -> Result<ReadyUpdate, String> {
        let response = client()?
            .get(&update.url)
            .header(ACCEPT, "application/octet-stream")
            .send()
            .await
            .and_then(|response| response.error_for_status())
            .map_err(|error| error.to_string())?;
        let mut archive = Vec::new();
        let mut chunks = response.bytes_stream();
        while let Some(chunk) = chunks.next().await {
            archive.extend_from_slice(&chunk.map_err(|error| error.to_string())?);
            if archive.len() > LARGEST_DOWNLOAD {
                return Err("the update is too large".to_string());
            }
        }
        verify(&archive, &update.signature, &self.public_key)?;
        Ok(ReadyUpdate { update, archive })
    }
}

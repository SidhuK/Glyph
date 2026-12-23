use std::collections::HashMap;
use std::path::Path;

use semver::Version;
use serde::Deserialize;

use super::AvailableUpdate;

const VERSION_KEY: &str = "CFBundleShortVersionString";

#[derive(Clone, Debug, Deserialize)]
pub(super) struct PlatformDownload {
    url: String,
    signature: String,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Downloads {
    PerPlatform {
        platforms: HashMap<String, PlatformDownload>,
    },
    Single(PlatformDownload),
}

#[derive(Debug, Deserialize)]
pub(super) struct ReleaseManifest {
    #[serde(alias = "name")]
    version: String,
    notes: Option<String>,
    pub_date: Option<String>,
    #[serde(flatten)]
    downloads: Downloads,
}

pub(super) fn platform_names() -> [String; 2] {
    let os = if cfg!(target_os = "macos") {
        "darwin"
    } else {
        std::env::consts::OS
    };
    let target = format!("{os}-{}", std::env::consts::ARCH);
    [format!("{target}-app"), target]
}

fn parse_version(version: &str) -> Result<Version, String> {
    Version::parse(version.trim_start_matches('v'))
        .map_err(|error| format!("invalid version {version}: {error}"))
}

impl ReleaseManifest {
    pub fn newer_than(
        self,
        current_version: &str,
        platforms: &[String],
    ) -> Result<Option<AvailableUpdate>, String> {
        let version = parse_version(&self.version)?;
        if version <= parse_version(current_version)? {
            return Ok(None);
        }
        let download = match self.downloads {
            Downloads::Single(download) => download,
            Downloads::PerPlatform { platforms: files } => platforms
                .iter()
                .find_map(|platform| files.get(platform))
                .cloned()
                .ok_or_else(|| format!("no update for {}", platforms.join(" or ")))?,
        };
        Ok(Some(AvailableUpdate {
            current_version: current_version.to_string(),
            version: version.to_string(),
            notes: self.notes,
            published_at: self.pub_date,
            url: download.url,
            signature: download.signature,
        }))
    }
}

fn bundle_version(app: &Path) -> Result<String, String> {
    let path = app.join("Contents/Info.plist");
    let text = std::fs::read_to_string(path).map_err(|error| error.to_string())?;
    let options = roxmltree::ParsingOptions {
        allow_dtd: true,
        ..Default::default()
    };
    let list = roxmltree::Document::parse_with_options(&text, options)
        .map_err(|error| error.to_string())?;
    let mut keys = list.descendants().filter(|node| node.has_tag_name("key"));
    keys.find(|key| key.text() == Some(VERSION_KEY))
        .and_then(|key| key.next_sibling_element()?.text())
        .map(ToOwned::to_owned)
        .ok_or_else(|| "the update does not say its version".to_string())
}

pub(super) fn check_version(offered: &AvailableUpdate, app: &Path) -> Result<(), String> {
    let found = parse_version(&bundle_version(app)?)?;
    if found != parse_version(&offered.version)? {
        return Err(format!(
            "the update holds version {found} and not {}",
            offered.version
        ));
    }
    if found <= parse_version(&offered.current_version)? {
        return Err(format!("the update holds the older version {found}"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn newer(
        manifest: serde_json::Value,
        current: &str,
    ) -> Result<Option<AvailableUpdate>, String> {
        let platforms = [
            "darwin-aarch64-app".to_string(),
            "darwin-aarch64".to_string(),
        ];
        serde_json::from_value::<ReleaseManifest>(manifest)
            .map_err(|error| error.to_string())?
            .newer_than(current, &platforms)
    }

    fn manifest(version: &str, platform: &str) -> serde_json::Value {
        json!({
            "version": version,
            "notes": "Fixes",
            "pub_date": "2026-12-12T07:26:23.814Z",
            "platforms": { platform: { "url": "https://example.com/a.tar.gz", "signature": "sig" } },
        })
    }

    #[test]
    fn offers_only_newer_versions() {
        let offered = |version, current| {
            newer(manifest(version, "darwin-aarch64"), current)
                .unwrap()
                .map(|update| update.version)
        };
        assert_eq!(offered("0.9.8", "0.9.7").as_deref(), Some("0.9.8"));
        assert_eq!(offered("v0.9.9", "0.9.9-alpha.2").as_deref(), Some("0.9.9"));
        assert_eq!(offered("0.9.9-alpha.1", "0.9.9-alpha.2"), None);
        assert_eq!(offered("0.9.8", "0.9.8"), None);
        assert_eq!(offered("0.9.8", "0.9.9-alpha.2"), None);
    }

    #[test]
    fn finds_the_file_for_this_platform() {
        let update = newer(manifest("2.0.0", "darwin-aarch64-app"), "1.0.0");
        assert_eq!(update.unwrap().unwrap().url, "https://example.com/a.tar.gz");
        let missing = newer(manifest("2.0.0", "windows-x86_64"), "1.0.0");
        assert!(missing.unwrap_err().contains("darwin-aarch64"));
        let single = json!({ "name": "2.0.0", "url": "https://example.com/b", "signature": "s" });
        assert_eq!(newer(single, "1.0.0").unwrap().unwrap().signature, "s");
    }
}

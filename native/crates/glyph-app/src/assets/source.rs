use std::borrow::Cow;

use anyhow::{Context as _, Result};
use gpui::{AssetSource, SharedString};

include!(concat!(env!("OUT_DIR"), "/embedded_files.rs"));

const DEFAULT_STROKE: &str = "stroke-width=\"1.5\"";

pub struct AppAssets;

pub fn embedded(path: &str) -> Option<&'static [u8]> {
    FILES
        .binary_search_by(|(name, _)| (*name).cmp(path))
        .ok()
        .map(|index| FILES[index].1)
}

pub(super) fn embedded_in(
    prefix: &str,
) -> impl Iterator<Item = (&'static str, &'static [u8])> + use<'_> {
    FILES
        .iter()
        .copied()
        .filter(move |(path, _)| path.starts_with(prefix))
}

fn restroked_icon(path: &str) -> Result<Option<Cow<'static, [u8]>>> {
    let Some((width, file)) = path
        .strip_prefix("icons/")
        .and_then(|rest| rest.split_once('/'))
    else {
        return Ok(None);
    };
    let width: f32 = width.parse().context("icon stroke width in asset path")?;
    let Some(bytes) = embedded(&format!("icons/{file}")) else {
        return Ok(None);
    };
    let svg = std::str::from_utf8(bytes)?;
    let restroked = svg.replacen(DEFAULT_STROKE, &format!("stroke-width=\"{width}\""), 1);
    Ok(Some(Cow::Owned(restroked.into_bytes())))
}

impl AssetSource for AppAssets {
    fn load(&self, path: &str) -> Result<Option<Cow<'static, [u8]>>> {
        if let Some(bytes) = embedded(path) {
            return Ok(Some(Cow::Borrowed(bytes)));
        }
        if let Some(icon) = restroked_icon(path)? {
            return Ok(Some(icon));
        }
        gpui_kit_assets::Assets.load(path)
    }

    fn list(&self, path: &str) -> Result<Vec<SharedString>> {
        let mut names: Vec<SharedString> = embedded_in(path).map(|(name, _)| name.into()).collect();
        names.extend(gpui_kit_assets::Assets.list(path)?);
        Ok(names)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::IconName;

    #[test]
    fn every_icon_is_embedded_with_the_default_stroke() {
        for icon in IconName::ALL {
            let bytes = embedded(&icon.path()).unwrap_or_else(|| panic!("{icon:?} is missing"));
            assert!(std::str::from_utf8(bytes).unwrap().contains(DEFAULT_STROKE));
            assert_eq!(IconName::from_name(icon.as_str()), Some(*icon));
        }
    }

    #[test]
    fn stroke_variants_change_only_the_stroke() {
        let bytes = AppAssets
            .load(&IconName::SidebarLeftIcon.path_with_stroke(1.8))
            .unwrap()
            .unwrap();
        let svg = std::str::from_utf8(&bytes).unwrap().to_owned();
        assert!(svg.contains("stroke-width=\"1.8\""));
        let original = embedded(&IconName::SidebarLeftIcon.path()).unwrap();
        assert_eq!(
            svg.replace("stroke-width=\"1.8\"", DEFAULT_STROKE)
                .as_bytes(),
            original
        );
    }

    #[test]
    fn unknown_assets_are_reported() {
        assert!(AppAssets.load("icons/NoSuchIcon.svg").is_err());
    }
}

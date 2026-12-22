use crate::settings::options::ReleaseChannel;

const STABLE_UPDATE_ENDPOINT: &str =
    "https://raw.githubusercontent.com/SidhuK/Glyph/update-manifests/stable/latest.json";
const ALPHA_UPDATE_ENDPOINT: &str =
    "https://raw.githubusercontent.com/SidhuK/Glyph/update-manifests/alpha/latest.json";

impl ReleaseChannel {
    pub fn endpoint(self) -> &'static str {
        match self {
            Self::Stable => STABLE_UPDATE_ENDPOINT,
            Self::Alpha => ALPHA_UPDATE_ENDPOINT,
        }
    }
}

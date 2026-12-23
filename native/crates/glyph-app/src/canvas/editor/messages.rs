use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
pub struct Look {
    pub dark: bool,
    pub variables: BTreeMap<String, String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[cfg_attr(test, derive(Deserialize))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum HostMessage {
    Load {
        revision: u32,
        text: String,
        name: String,
        hint_seen: bool,
    },
    Look {
        look: Look,
    },
    Language {
        code: String,
    },
    Active {
        active: bool,
    },
    Read {
        id: u32,
    },
    DropNote {
        path: String,
        x: f32,
        y: f32,
    },
}

#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Eq)]
#[cfg_attr(test, derive(Serialize))]
#[serde(rename_all = "camelCase")]
pub enum LoadProblem {
    AgentCanvas,
    Document,
}

#[derive(Clone, Debug, Deserialize, PartialEq)]
#[cfg_attr(test, derive(Serialize))]
#[serde(
    tag = "type",
    rename_all = "camelCase",
    rename_all_fields = "camelCase"
)]
pub enum PageMessage {
    Ready,
    Loaded {
        revision: u32,
    },
    LoadFailed {
        revision: u32,
        reason: LoadProblem,
        message: String,
    },
    Changed,
    Drawn,
    Typing {
        typing: bool,
    },
    Text {
        id: u32,
        text: Option<String>,
    },
    OpenNote {
        path: String,
    },
    OpenLink {
        address: String,
    },
    Export {
        name: String,
        data: String,
    },
    Failed {
        message: String,
    },
}

#[cfg(test)]
mod tests {
    use serde_json::Value;

    use super::*;

    const SAMPLES: &str = include_str!("../../../../../canvas-page/messages.json");

    fn samples(from: &str) -> Vec<Value> {
        let samples: Value = serde_json::from_str(SAMPLES).unwrap();
        samples[from].as_array().unwrap().clone()
    }

    #[test]
    fn the_page_and_the_app_share_their_messages() {
        for sample in samples("fromApp") {
            let message: HostMessage = serde_json::from_value(sample.clone()).unwrap();
            assert_eq!(serde_json::to_value(message).unwrap(), sample);
        }
        for sample in samples("fromPage") {
            let message: PageMessage = serde_json::from_value(sample.clone()).unwrap();
            assert_eq!(serde_json::to_value(message).unwrap(), sample);
        }
    }

    #[test]
    fn unknown_messages_are_refused() {
        for text in [r#"{"type":"run"}"#, r#"{"type":"text","id":"1"}"#, "[]"] {
            assert!(serde_json::from_str::<PageMessage>(text).is_err());
        }
    }
}

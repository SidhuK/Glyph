use gpui::SharedString;

use crate::t;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditorMode {
    #[default]
    Edit,
    Preview,
    Raw,
}

impl EditorMode {
    pub const ALL: [Self; 3] = [Self::Edit, Self::Preview, Self::Raw];

    pub const fn id(self) -> &'static str {
        match self {
            Self::Edit => "rich",
            Self::Preview => "preview",
            Self::Raw => "plain",
        }
    }

    pub fn from_id(id: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|mode| mode.id() == id)
    }

    pub fn label(self) -> SharedString {
        match self {
            Self::Raw => t!("editor:mode.raw"),
            Self::Edit => t!("editor:mode.rich"),
            Self::Preview => t!("editor:mode.preview"),
        }
    }

    pub fn is_raw(self) -> bool {
        self == Self::Raw
    }
}

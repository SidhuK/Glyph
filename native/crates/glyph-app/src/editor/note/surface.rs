use gpui::{Pixels, px};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Pane,
    Embedded,
    Inline,
}

impl Surface {
    pub fn has_ribbon(self) -> bool {
        self == Self::Pane
    }

    pub fn fits_content(self) -> bool {
        self == Self::Inline
    }

    pub fn trailing(self) -> Pixels {
        match self {
            Self::Pane | Self::Embedded => px(40.),
            Self::Inline => px(0.),
        }
    }

    pub fn lead_in(self, height: Pixels) -> Pixels {
        match self {
            Self::Pane => height * 0.09 + px(18.),
            Self::Embedded => px(12.),
            Self::Inline => px(0.),
        }
    }

    pub fn lead_out(self, height: Pixels) -> Pixels {
        match self {
            Self::Pane => height * 0.5,
            Self::Embedded => px(12.),
            Self::Inline => px(0.),
        }
    }
}

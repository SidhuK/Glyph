use gpui::{Pixels, px};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Surface {
    #[default]
    Pane,
    Embedded,
}

impl Surface {
    pub fn has_ribbon(self) -> bool {
        self == Self::Pane
    }

    pub fn lead_in(self, height: Pixels) -> Pixels {
        match self {
            Self::Pane => height * 0.09 + px(18.),
            Self::Embedded => px(12.),
        }
    }

    pub fn lead_out(self, height: Pixels) -> Pixels {
        match self {
            Self::Pane => height * 0.5,
            Self::Embedded => px(12.),
        }
    }
}

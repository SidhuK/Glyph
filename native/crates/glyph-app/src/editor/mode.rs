#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum EditorMode {
    #[default]
    Edit,
    Preview,
    Raw,
}

impl EditorMode {
    pub const ALL: [Self; 3] = [Self::Edit, Self::Preview, Self::Raw];

    pub fn is_raw(self) -> bool {
        self == Self::Raw
    }
}

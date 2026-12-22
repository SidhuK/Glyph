pub type HostResult<T> = Result<T, String>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Version(pub u64);

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StoredText {
    pub text: String,
    pub version: Version,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteOutcome {
    Saved(Version),
    Conflict,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum HostEvent {
    Changed,
    Removed,
    LinksChanged,
}

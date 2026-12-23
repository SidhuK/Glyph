use std::{ffi::OsString, fmt, path::PathBuf};

const PROCESS_SERIAL_NUMBER: &str = "-psn_";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Arguments {
    pub space: Option<PathBuf>,
    pub home: Option<PathBuf>,
    pub gallery: bool,
    pub open: Vec<OsString>,
    #[cfg(debug_assertions)]
    pub command_socket: Option<PathBuf>,
    #[cfg(debug_assertions)]
    pub sample_areas: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ArgumentError {
    MissingValue(&'static str),
    Unknown(OsString),
}

impl fmt::Display for ArgumentError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingValue(flag) => write!(formatter, "{flag} needs a path"),
            Self::Unknown(argument) => {
                write!(formatter, "unknown argument {}", argument.to_string_lossy())
            }
        }
    }
}

impl std::error::Error for ArgumentError {}

impl Arguments {
    pub fn parse(arguments: impl IntoIterator<Item = OsString>) -> Result<Self, ArgumentError> {
        let mut parsed = Self::default();
        let mut arguments = arguments.into_iter();
        while let Some(argument) = arguments.next() {
            let mut path = |flag| {
                arguments
                    .next()
                    .map(PathBuf::from)
                    .ok_or(ArgumentError::MissingValue(flag))
            };
            match argument.to_str() {
                Some("--gallery") => parsed.gallery = true,
                Some("--space") => parsed.space = Some(path("--space")?),
                Some("--home") => parsed.home = Some(path("--home")?),
                #[cfg(debug_assertions)]
                Some("--sample-areas") => parsed.sample_areas = true,
                #[cfg(debug_assertions)]
                Some("--command-socket") => {
                    parsed.command_socket = Some(path("--command-socket")?);
                }
                Some(flag) if flag.starts_with(PROCESS_SERIAL_NUMBER) => {}
                Some(flag) if flag.starts_with("--") => {
                    return Err(ArgumentError::Unknown(argument));
                }
                _ => parsed.open.push(argument),
            }
        }
        Ok(parsed)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(arguments: &[&str]) -> Result<Arguments, ArgumentError> {
        Arguments::parse(arguments.iter().map(OsString::from))
    }

    #[test]
    fn reads_paths_and_rejects_unknown_flags() {
        let parsed = parse(&["--space", "/notes", "--gallery"]).unwrap();
        assert_eq!(parsed.space, Some("/notes".into()));
        assert!(parsed.gallery);
        let opened = parse(&["-psn_0_1", "note.md", "glyph://open/space?space=/a"]).unwrap();
        assert_eq!(opened.open, ["note.md", "glyph://open/space?space=/a"]);
        assert_eq!(
            parse(&["--home"]),
            Err(ArgumentError::MissingValue("--home"))
        );
        assert_eq!(
            parse(&["--nope"]),
            Err(ArgumentError::Unknown("--nope".into()))
        );
    }
}

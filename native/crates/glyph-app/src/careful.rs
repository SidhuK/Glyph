use glyph_core::diagnostics::{Panicked, contained};

use crate::t;

pub fn unexpected_problem() -> String {
    t!("app.unexpectedProblem").into()
}

pub fn careful<T>(work: impl FnOnce() -> Result<T, String>) -> Result<T, String> {
    contained(work).unwrap_or_else(|Panicked| Err(unexpected_problem()))
}

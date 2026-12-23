use std::sync::{Arc, Mutex, PoisonError};

use super::save::Written;
use crate::editor::host::HostResult;

#[derive(Clone, Default)]
pub(super) struct Outcome(Arc<Mutex<Option<HostResult<Written>>>>);

impl Outcome {
    pub(super) fn put(&self, result: HostResult<Written>) {
        *self.0.lock().unwrap_or_else(PoisonError::into_inner) = Some(result);
    }

    pub(super) fn take_if(
        &self,
        wanted: impl Fn(&HostResult<Written>) -> bool,
    ) -> Option<HostResult<Written>> {
        let mut held = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        held.take_if(|result| wanted(result))
    }
}

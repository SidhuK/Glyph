use std::{collections::HashMap, sync::Mutex};
use tokio_util::sync::CancellationToken;

#[derive(Default)]
struct Job {
    cancel: CancellationToken,
    has_replied: bool,
}

#[derive(Default)]
pub struct AiState {
    jobs: Mutex<HashMap<String, Job>>,
}

impl AiState {
    fn jobs(&self) -> std::sync::MutexGuard<'_, HashMap<String, Job>> {
        self.jobs.lock().unwrap_or_else(|p| p.into_inner())
    }

    pub fn register(&self, job_id: &str) -> CancellationToken {
        let job = Job::default();
        let token = job.cancel.clone();
        self.jobs().insert(job_id.to_string(), job);
        token
    }

    pub fn mark_replied(&self, job_id: &str) {
        if let Some(job) = self.jobs().get_mut(job_id) {
            job.has_replied = true;
        }
    }

    pub fn has_replied(&self, job_id: &str) -> bool {
        self.jobs().get(job_id).is_some_and(|job| job.has_replied)
    }

    pub fn cancel(&self, job_id: &str) {
        if let Some(job) = self.jobs().get(job_id) {
            job.cancel.cancel();
        }
    }

    pub fn finish(&self, job_id: &str) {
        self.jobs().remove(job_id);
    }
}

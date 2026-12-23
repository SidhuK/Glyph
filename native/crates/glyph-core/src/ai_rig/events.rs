use super::types::AiChunkEvent;
use crate::Core;

pub fn emit_chunk(core: &Core, job_id: &str, full: &mut String, delta: &str) {
    if delta.is_empty() {
        return;
    }
    full.push_str(delta);
    core.ai().mark_replied(job_id);
    core.emit(AiChunkEvent {
        job_id: job_id.to_string(),
        delta: delta.to_string(),
    });
}

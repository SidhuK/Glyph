use tauri::{AppHandle, Emitter};

use super::types::AiChunkEvent;

pub fn emit_chunk(app: &AppHandle, job_id: &str, full: &mut String, delta: &str) {
    if delta.is_empty() {
        return;
    }
    full.push_str(delta);
    let _ = app.emit(
        "ai:chunk",
        AiChunkEvent {
            job_id: job_id.to_string(),
            delta: delta.to_string(),
        },
    );
}

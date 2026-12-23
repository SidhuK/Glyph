use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Mutex;

use super::source::UpdateSource;
use super::{AvailableUpdate, ReadyUpdate};
use crate::app_core::Core;
use crate::events::CoreEvent;
use crate::settings::options::ReleaseChannel;
use crate::settings::{last_update_check_set, settings_load, SettingsScope};

pub const UPDATE_CHECK_INTERVAL: Duration = Duration::from_secs(3 * 60 * 60);

#[derive(Debug, Default)]
pub struct UpdateState {
    ready: Mutex<Option<(ReleaseChannel, Arc<ReadyUpdate>)>>,
}

fn release_channel(core: &Core) -> ReleaseChannel {
    settings_load(core, &SettingsScope::default())
        .ui
        .release_channel
}

fn source_for(core: &Core, channel: ReleaseChannel) -> UpdateSource {
    let configured = core.update_source().cloned();
    configured.unwrap_or_else(|| UpdateSource::for_channel(channel))
}

async fn check(core: &Core, source: &UpdateSource) -> Result<Option<AvailableUpdate>, String> {
    let update = source.check(&core.info().version).await?;
    let core = core.clone();
    let now = chrono::Utc::now().timestamp_millis();
    tokio::task::spawn_blocking(move || last_update_check_set(&core, Some(now)))
        .await
        .map_err(|error| error.to_string())??;
    Ok(update)
}

pub async fn update_check(core: &Core) -> Result<Option<AvailableUpdate>, String> {
    let task_core = core.clone();
    core.run(async move {
        let source = source_for(&task_core, release_channel(&task_core));
        check(&task_core, &source).await
    })
    .await
}

pub(super) async fn download_ready(
    core: &Core,
    channel: ReleaseChannel,
    source: &UpdateSource,
) -> Result<Option<Arc<ReadyUpdate>>, String> {
    let mut ready = core.updates().ready.lock().await;
    if let Some((_, update)) = ready.as_ref().filter(|(known, _)| *known == channel) {
        return Ok(Some(update.clone()));
    }
    let Some(update) = check(core, source).await? else {
        return Ok(None);
    };
    let update = Arc::new(source.download(update).await?);
    *ready = Some((channel, update.clone()));
    core.emit(CoreEvent::UpdateReady(update.update.clone()));
    Ok(Some(update))
}

pub async fn update_download_ready(core: &Core) -> Result<Option<Arc<ReadyUpdate>>, String> {
    let task_core = core.clone();
    core.run(async move {
        let channel = release_channel(&task_core);
        download_ready(&task_core, channel, &source_for(&task_core, channel)).await
    })
    .await
}

pub fn update_ready(core: &Core) -> Option<Arc<ReadyUpdate>> {
    let ready = core.updates().ready.try_lock().ok()?;
    let (channel, update) = ready.as_ref()?;
    (*channel == release_channel(core)).then(|| update.clone())
}

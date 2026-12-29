use trunk_git::error::TrunkError;

use super::agent;
use super::system::System;
use super::waits::{Clock, Wait, until};

pub(super) async fn unmap(system: &impl System) -> Result<(), TrunkError> {
    match system.mapping().await? {
        Some(target) if agent::is_the_listener(&target) => system.unmap().await,
        _ => Ok(()),
    }
}

pub(super) enum JobEnd {
    Stopped,
    StillRunning,
}

pub(super) async fn stop_job(
    system: &impl System,
    clock: &impl Clock,
) -> Result<JobEnd, TrunkError> {
    if !system.loaded().await? {
        return Ok(JobEnd::Stopped);
    }

    system.bootout().await?;
    let unloaded = move || async move { Ok(!system.loaded().await?) };

    if until(clock, Wait::Stopping, unloaded).await? {
        Ok(JobEnd::Stopped)
    } else {
        Ok(JobEnd::StillRunning)
    }
}

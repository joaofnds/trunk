use trunk_git::error::TrunkError;

use super::agent;
use super::system::System;
use super::waits::{Clock, Wait, until};

/// Takes away Trunk's own mapping of the sharing port, and leaves any other.
pub(super) async fn unmap(system: &impl System) -> Result<(), TrunkError> {
    match system.mapping().await? {
        Some(target) if agent::is_the_listener(&target) => system.unmap().await,
        _ => Ok(()),
    }
}

/// Stops the listener's job where launchd has one, and says whether it ended in time.
pub(super) async fn stop_job(system: &impl System, clock: &impl Clock) -> Result<bool, TrunkError> {
    if !system.loaded().await? {
        return Ok(true);
    }

    system.bootout().await?;
    let unloaded = move || async move { Ok(!system.loaded().await?) };

    until(clock, Wait::Stopping, unloaded).await
}

use std::future::Future;
use ts_rs::TS;

use serde::Serialize;
use trunk_git::error::{Code, TrunkError};

use super::agent;
use super::host::{Host, Places};
use super::remove_if_there::remove_if_there;
use super::state::{State, read};
use super::system::System;
use super::waits::{Wait, Waits};

/// What Turn Off did, and each piece it could not remove.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, TS)]
#[ts(rename = "SharingTurnedOff")]
#[serde(rename_all = "camelCase")]
pub(crate) struct TurnedOff {
    pub state: State,
    pub left: Vec<String>,
}

/// Turn sharing off: the mapping first, so no viewer reaches a listener being
/// stopped, then the job, and the listener's files once launchd has released the
/// job, which it does once the job's process has ended, so the last exit that
/// process writes as it ends is removed with them. Each piece is removed when it is
/// there, whatever happened to the others.
pub(crate) async fn turn_off<Paused, Expired>(
    system: &impl System,
    host: &Host,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> TurnedOff
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    let left = match host {
        Host::Mac(places) => remove_pieces(system, places, waits).await,
        Host::OtherSystem => Vec::new(),
    };

    TurnedOff {
        state: read(system, host).await,
        left,
    }
}

/// Remove each piece of sharing, and say which are left and why.
async fn remove_pieces<Paused, Expired>(
    system: &impl System,
    places: &Places,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> Vec<String>
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    let mut left = Vec::new();

    if let Err(why) = unmap(system).await {
        left.push(format!("the Serve mapping: {why}"));
    }

    match stop_job(system, waits).await {
        Ok(()) => left.extend(remove_files(places)),
        Err(error) => left.push(error.message),
    }

    left
}

/// Remove the sharing port's mapping when it is Trunk's.
async fn unmap(system: &impl System) -> Result<(), TrunkError> {
    match system.mapping().await? {
        Some(target) if agent::is_the_listener(&target) => system.unmap().await,
        _ => Ok(()),
    }
}

/// Stop the listener's job and see launchd release it, or say what is left of it.
async fn stop_job<Paused, Expired>(
    system: &impl System,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> Result<(), TrunkError>
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    let failed = |error: TrunkError| TrunkError {
        message: format!("the listener's job: {error}"),
        ..error
    };
    if !system.loaded().await.map_err(failed)? {
        return Ok(());
    }

    system.bootout().await.map_err(failed)?;
    if !waits.released(system).await.map_err(failed)? {
        return Err(TrunkError::new(
            Code::ListenerNotStopped,
            "the listener, which did not stop in time",
        ));
    }

    Ok(())
}

/// Remove the listener's files, and say which could not be.
fn remove_files(places: &Places) -> Vec<String> {
    [
        ("the launch agent", &places.plist),
        ("the listener's last exit", &places.last_exit),
        ("the listener's refusals", &places.refusals),
        ("the listener's secret", &places.secret),
    ]
    .into_iter()
    .filter_map(|(piece, path)| {
        let error = remove_if_there(path).err()?;
        Some(format!("{piece}: {error}"))
    })
    .collect()
}

#[cfg(test)]
mod tests;

use ts_rs::TS;

use serde::Serialize;

use super::host::{Host, Places};
use super::state::{State, read};
use super::stopping::{stop_job, unmap};
use super::system::System;
use super::waits::Clock;
use crate::activity::Activity;
use crate::storage::remove_if_there;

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
pub(crate) async fn turn_off(
    activity: &Activity,
    system: &impl System,
    host: &Host,
    clock: &impl Clock,
) -> TurnedOff {
    let left = match host {
        Host::Mac(places) => remove_pieces(activity, system, places, clock).await,
        Host::OtherSystem => Vec::new(),
    };

    TurnedOff {
        state: read(system, host).await,
        left,
    }
}

async fn remove_pieces(
    activity: &Activity,
    system: &impl System,
    places: &Places,
    clock: &impl Clock,
) -> Vec<String> {
    let mut left = Vec::new();

    if let Err(why) = unmap(system).await {
        left.push(format!("the Serve mapping: {why}"));
    }

    match stop_job(system, clock).await {
        Ok(true) => {
            let places = places.clone();
            let kept = activity
                .run_blocking(move || Ok(remove_files(&places)))
                .await;
            left.extend(kept.unwrap_or_else(|error| vec![error.message]));
        }
        Ok(false) => left.push("the listener, which did not stop in time".to_owned()),
        Err(error) => left.push(format!("the listener's job: {error}")),
    }

    left
}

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

use trunk_git::error::{Code, TrunkError};

use super::agent::TARGET;
use super::host::{Host, Places};
use super::kind::{Kind, ONLY_ON_MACOS};
use super::state::{State, read};
use super::stopping::{JobEnd, stop_job, unmap};
use super::system::{Listener, System};
use super::waits::{Clock, Wait, until};
use crate::activity::Activity;
use crate::serve::secret::Secret;
use crate::storage::remove_if_there;

/// Whatever runs of it is stopped first, so the files a listener reads are written only
/// once none runs. The listener starts before the mapping, so the mapping never points at
/// nothing.
pub(crate) async fn turn_on(
    activity: &Activity,
    system: &impl System,
    host: &Host,
    secret: &Secret,
    clock: &impl Clock,
) -> Result<State, TrunkError> {
    let places = allowed(host, &read(system, host).await.sharing)?;

    stop_what_runs(system, clock).await?;
    let (written, kept) = (places.clone(), secret.clone());
    activity
        .run_blocking(move || write_files(&written, &kept))
        .await?;
    start_listener(system, places, clock).await?;
    map_port(system, secret.target(TARGET)).await?;

    Ok(read(system, host).await)
}

fn allowed<'host>(host: &'host Host, sharing: &Kind) -> Result<&'host Places, TrunkError> {
    let Host::Mac(places) = host else {
        return Err(refused(ONLY_ON_MACOS));
    };

    sharing
        .refusal()
        .map_or(Ok(places), |why| Err(refused(&why)))
}

fn refused(why: &str) -> TrunkError {
    TrunkError::new(
        Code::SharingRefused,
        format!("Could not turn on sharing: {why}"),
    )
}

async fn stop_what_runs(system: &impl System, clock: &impl Clock) -> Result<(), TrunkError> {
    unmap(system).await?;

    match stop_job(system, clock).await? {
        JobEnd::Stopped => Ok(()),
        JobEnd::StillRunning => Err(TrunkError::new(
            Code::ListenerNotStopped,
            "The listener that was running did not stop in time",
        )),
    }
}

fn write_files(places: &Places, secret: &Secret) -> Result<(), TrunkError> {
    secret.write(&places.secret).map_err(|error| {
        unwritten(format!(
            "The listener's secret could not be written: {error}"
        ))
    })?;

    if let Some(folder) = places.plist.parent() {
        std::fs::create_dir_all(folder).map_err(|error| {
            unwritten(format!(
                "The folder for the launch agent could not be made: {error}"
            ))
        })?;
    }

    std::fs::write(&places.plist, places.job().plist())
        .map_err(|error| unwritten(format!("The launch agent could not be written: {error}")))?;

    remove_if_there(&places.last_exit).map_err(|error| {
        unwritten(format!(
            "The listener's last exit, from an earlier run, could not be removed: {error}"
        ))
    })
}

fn unwritten(why: String) -> TrunkError {
    TrunkError::new(Code::IoError, why)
}

async fn start_listener(
    system: &impl System,
    places: &Places,
    clock: &impl Clock,
) -> Result<(), TrunkError> {
    system.bootstrap(&places.plist).await?;

    let listening = &Listener::Program(places.program.clone());
    let answering = move || async move { Ok(system.listener().await? == *listening) };
    if until(clock, Wait::Listening, answering).await? {
        return Ok(());
    }

    let why = places
        .last_reason()
        .await
        .unwrap_or_else(|| "it did not start in time".to_owned());

    Err(TrunkError::new(
        Code::ListenerNotAnswering,
        format!("The listener is not answering: {why}"),
    ))
}

async fn map_port(system: &impl System, target: String) -> Result<(), TrunkError> {
    system.map(&target).await?;

    if system.mapping().await? != Some(target) {
        return Err(TrunkError::new(
            Code::SharingNotMapped,
            "Tailscale did not map the port, so check that HTTPS is on for this tailnet in its admin console",
        ));
    }

    Ok(())
}

#[cfg(test)]
mod tests;

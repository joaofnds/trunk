use std::future::Future;

use trunk_git::error::{Code, TrunkError};

use super::agent::{self, TARGET};
use super::host::{Host, Places};
use super::remove_if_there::remove_if_there;
use super::state::{Kind, State, read};
use super::system::{Listener, System};
use super::waits::{Wait, Waits};
use crate::serve::last_exit;
use crate::serve::secret::Secret;

/// Turn sharing on: whatever runs of it stopped first, so the files a listener
/// reads are written only once none runs, then the listener, so the mapping never
/// points at nothing, admitting only requests whose path starts with `secret`, and
/// then the mapping behind it.
///
/// # Errors
///
/// Returns why in words a user is shown, with sharing left as far as it got, which
/// Turn Off cleans up.
pub(crate) async fn turn_on<Paused, Expired>(
    system: &impl System,
    host: &Host,
    secret: &Secret,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> Result<State, TrunkError>
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    let places = allowed(host, &read(system, host).await)?;

    stop_what_runs(system, waits).await?;
    write_files(places, secret)?;
    start_listener(system, places, waits).await?;
    map_port(system, secret.target(TARGET)).await?;

    Ok(read(system, host).await)
}

/// The places of the Mac to turn sharing on for, when `state` offers it.
fn allowed<'host>(host: &'host Host, state: &State) -> Result<&'host Places, TrunkError> {
    match host {
        Host::Mac(places) if state.can_turn_on => Ok(places),
        _ => Err(TrunkError::new(
            Code::SharingRefused,
            format!("Sharing cannot be turned on: {}", refusal(state)),
        )),
    }
}

/// Why `state` offers no Turn On, in words a user is shown.
fn refusal(state: &State) -> String {
    match state.kind {
        Kind::OtherSystem => "sharing is available on macOS".to_owned(),
        Kind::Unavailable => state.reasons.join(", "),
        Kind::BlockedByMapping => "the sharing port is mapped to something else".to_owned(),
        Kind::BlockedBySquatter => "something else holds the listener's port".to_owned(),
        Kind::TurnedOffInLoginItems => "it is turned off in Login Items".to_owned(),
        Kind::On => "it is on".to_owned(),
        Kind::Off | Kind::OnNotAnswering | Kind::PartlyOn => String::new(),
    }
}

async fn stop_what_runs<Paused, Expired>(
    system: &impl System,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> Result<(), TrunkError>
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    let mapping = system.mapping().await?;
    if mapping.is_some_and(|target| agent::is_the_listener(&target)) {
        system.unmap().await?;
    }

    if !system.loaded().await? {
        return Ok(());
    }

    system.bootout().await?;
    if !waits.released(system).await? {
        return Err(TrunkError::new(
            Code::ListenerNotStopped,
            "The listener that was running did not stop in time",
        ));
    }

    Ok(())
}

/// Write the files the listener starts from, and remove the last exit an earlier
/// run left.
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

    std::fs::write(&places.plist, agent::written(&places.program, &places.data))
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

async fn start_listener<Paused, Expired>(
    system: &impl System,
    places: &Places,
    waits: &Waits<impl Fn() -> Paused + Sync, impl Fn(Wait) -> Expired + Sync>,
) -> Result<(), TrunkError>
where
    Paused: Future<Output = ()> + Send,
    Expired: Future<Output = ()> + Send,
{
    system.bootstrap(&places.plist).await?;

    let listening = &Listener::Program(places.program.clone());
    let answering = move || async move { Ok(system.listener().await? == *listening) };
    if waits.until(Wait::Listening, answering).await? {
        return Ok(());
    }

    let why =
        last_exit::read(&places.last_exit).unwrap_or_else(|| "it did not start in time".to_owned());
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

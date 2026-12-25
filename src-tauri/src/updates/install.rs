use std::sync::Arc;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::resume_after_update;
use super::{
    Phase, UpdateState, UpdateStatus,
    feed::{Candidate, untrusted},
    record::{self, Intent},
};
use crate::activity::{ActivityState, UpdatePermit};

pub(crate) fn prepare<R: Runtime>(
    app: &AppHandle<R>,
    version: &str,
) -> Result<UpdatePermit, TrunkError> {
    let mut coordinator = UpdateState::of(app);
    if coordinator.status.phase != Phase::Ready
        || coordinator.status.version.as_deref() != Some(version)
        || coordinator.bytes.is_none()
    {
        return Err(stale("The downloaded update is no longer ready"));
    }

    let permit = app.state::<ActivityState>().begin_drain()?;
    coordinator.preparation = Some(permit.clone());
    coordinator.status.phase = Phase::Preparing;
    coordinator.status.message = None;
    coordinator.emit(app);
    drop(coordinator);

    Ok(permit)
}

pub(crate) fn drained<R: Runtime>(
    app: &AppHandle<R>,
    permit: &UpdatePermit,
) -> Result<(), TrunkError> {
    app.state::<ActivityState>().wait_for_preparation(permit)?;

    Ok(())
}

pub(crate) fn abort<R: Runtime>(
    app: &AppHandle<R>,
    permit: &UpdatePermit,
) -> Result<UpdateStatus, TrunkError> {
    let mut coordinator = UpdateState::of(app);
    if coordinator.preparation.as_ref() != Some(permit) {
        return Err(stale("Update preparation is no longer current"));
    }

    app.state::<ActivityState>().cancel_prepare(permit)?;
    coordinator.preparation = None;
    coordinator.settle(None);
    let status = coordinator.emit(app);
    drop(coordinator);
    resume_after_update(app)?;

    Ok(status)
}

pub(crate) fn install<R: Runtime>(
    app: &AppHandle<R>,
    version: &str,
    permit: &UpdatePermit,
) -> Result<(), TrunkError> {
    let (candidate, bytes) = begin(app, version, permit)?;

    if let Err(error) = preflight(app, &candidate, &bytes) {
        reopen(app, permit, &error)?;
        return Err(error);
    }

    // Admission remains closed through the real installer and process restart.
    // A failed installer may already have replaced part of the bundle. Do not
    // resume writes based only on an executable hash or the plugin's error.
    if candidate.update.install(bytes.as_slice()).is_err() {
        ask_for_manual_recovery(app, &candidate.update.version);
        return Err(TrunkError::new(
            Code::UpdateRecovery,
            "Installation could not be confirmed; manual recovery is required",
        ));
    }

    app.restart();
}

fn begin<R: Runtime>(
    app: &AppHandle<R>,
    version: &str,
    permit: &UpdatePermit,
) -> Result<(Candidate, Arc<Vec<u8>>), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let downloaded = coordinator.candidate.clone().zip(coordinator.bytes.clone());
    let Some(downloaded) = downloaded.filter(|_| {
        coordinator.status.phase == Phase::Preparing
            && coordinator.preparation.as_ref() == Some(permit)
            && coordinator.status.version.as_deref() == Some(version)
    }) else {
        return Err(stale("Update preparation is no longer current"));
    };

    app.state::<ActivityState>().finish_prepare(permit)?;
    coordinator.status.phase = Phase::Installing;
    coordinator.emit(app);
    drop(coordinator);

    Ok(downloaded)
}

fn preflight<R: Runtime>(
    app: &AppHandle<R>,
    candidate: &Candidate,
    bytes: &[u8],
) -> Result<(), TrunkError> {
    candidate
        .update
        .verify(bytes)
        .map_err(|_| untrusted("The downloaded update failed verification"))?;
    #[cfg(not(feature = "drive"))]
    save_window_state(app)?;

    record_intent(app, candidate)
}

#[cfg(not(feature = "drive"))]
fn save_window_state<R: Runtime>(app: &AppHandle<R>) -> Result<(), TrunkError> {
    use tauri_plugin_window_state::{AppHandleExt, StateFlags};

    let unsaved = |message: String| TrunkError::new(Code::UpdateWindowState, message);
    let (saved, result) = std::sync::mpsc::sync_channel(1);
    let handle = app.clone();
    app.run_on_main_thread(move || {
        let _ = saved.send(handle.save_window_state(StateFlags::all()));
    })
    .map_err(|error| {
        unsaved(format!(
            "Window state could not be scheduled for saving: {error}"
        ))
    })?;

    result
        .recv_timeout(std::time::Duration::from_secs(10))
        .map_err(|_| {
            unsaved("Window state saving did not finish; the update was not installed".to_owned())
        })?
        .map_err(|error| {
            unsaved(format!(
                "Window state could not be saved, so the update was not installed: {error}"
            ))
        })
}

fn record_intent<R: Runtime>(app: &AppHandle<R>, candidate: &Candidate) -> Result<(), TrunkError> {
    let data_dir = crate::data_folder::of(app)?;
    let mut coordinator = UpdateState::of(app);
    coordinator.record.intent = Some(Intent {
        from_version: coordinator.status.current_version.clone(),
        to_version: candidate.update.version.clone(),
        target: candidate.update.target.clone(),
        artifact_sha256: candidate.artifact.hash.clone(),
    });
    let saved = record::save(&data_dir, &coordinator.record);
    if saved.is_err() {
        coordinator.record.intent = None;
    }

    saved
}

fn reopen<R: Runtime>(
    app: &AppHandle<R>,
    permit: &UpdatePermit,
    error: &TrunkError,
) -> Result<(), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    app.state::<ActivityState>().recover_install(permit)?;
    coordinator.preparation = None;
    coordinator.settle(Some(error.message.clone()));
    coordinator.emit(app);
    drop(coordinator);
    resume_after_update(app)?;

    Ok(())
}

fn ask_for_manual_recovery<R: Runtime>(app: &AppHandle<R>, version: &str) {
    let mut coordinator = UpdateState::of(app);
    coordinator.status.phase = Phase::Recovery;
    coordinator.status.message = Some(format!(
        "The installer did not finish. Quit Trunk and install version {version} or a newer stable release using the same installation method. Your saved data is outside the application bundle."
    ));
    coordinator.emit(app);
}

fn stale(message: &str) -> TrunkError {
    TrunkError::new(Code::UpdateStale, message)
}

#[cfg(test)]
mod tests;

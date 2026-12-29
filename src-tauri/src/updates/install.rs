use tauri::{AppHandle, Manager, Runtime};
use tauri_plugin_updater::Update;
use trunk_git::error::{Code, TrunkError};

use super::resume_after_update;
use super::stage::{Download, Offer, Stage};
use super::{UpdateState, UpdateStatus, feed::verify, record};
use crate::activity::{ActivityState, UpdatePermit};

pub(crate) fn prepare<R: Runtime>(
    app: &AppHandle<R>,
    version: &str,
) -> Result<UpdatePermit, TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let ready = match &coordinator.stage {
        Stage::Resting {
            offer: Offer::Downloaded(download),
            ..
        } if download.update.version == version => download.clone(),
        _ => return Err(stale("The downloaded update is no longer ready")),
    };

    let permit = app.state::<ActivityState>().begin_drain()?;
    coordinator.stage = Stage::Preparing(ready);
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
    if !matches!(coordinator.stage, Stage::Preparing(_)) {
        return Err(stale("Update preparation is no longer current"));
    }

    app.state::<ActivityState>().cancel_prepare(permit)?;
    coordinator.settle(|offer| (offer, None));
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
    install_with(app, version, permit, |update, bytes| update.install(bytes))?;

    // Tauri's own restart opens the new copy while this one still quits.
    #[cfg(target_os = "macos")]
    match super::relaunch::once_this_copy_quits() {
        Ok(()) => {
            app.exit(0);
            return Ok(());
        }
        Err(error) => eprintln!("Trunk could not wait to open its new version: {error}"),
    }

    app.restart();
}

fn install_with<R: Runtime>(
    app: &AppHandle<R>,
    version: &str,
    permit: &UpdatePermit,
    run_installer: impl FnOnce(&Update, &[u8]) -> tauri_plugin_updater::Result<()>,
) -> Result<(), TrunkError> {
    let Download { update, bytes } = begin(app, version, permit)?;

    let installed = preflight(app, &update, &bytes)
        .and_then(|()| run_installer(&update, &bytes).map_err(|error| not_installed(&error)));
    if let Err(error) = installed {
        reopen(app, permit, &error)?;
        return Err(error);
    }

    app.state::<ActivityState>().finish_install(permit)?;

    Ok(())
}

fn begin<R: Runtime>(
    app: &AppHandle<R>,
    version: &str,
    permit: &UpdatePermit,
) -> Result<Download, TrunkError> {
    let mut coordinator = UpdateState::of(app);
    let prepared = match &coordinator.stage {
        Stage::Preparing(download) if download.update.version == version => download.clone(),
        _ => return Err(stale("Update preparation is no longer current")),
    };

    app.state::<ActivityState>().finish_prepare(permit)?;
    coordinator.stage = Stage::Installing(prepared.clone());
    coordinator.emit(app);
    drop(coordinator);

    Ok(prepared)
}

fn preflight<R: Runtime>(
    app: &AppHandle<R>,
    update: &Update,
    bytes: &[u8],
) -> Result<(), TrunkError> {
    verify(update, bytes)?;
    #[cfg(not(feature = "drive"))]
    save_window_state(app)?;

    record_installing(app, update)
}

#[cfg(not(feature = "drive"))]
fn save_window_state<R: Runtime>(app: &AppHandle<R>) -> Result<(), TrunkError> {
    use std::time::Duration;

    use tauri_plugin_window_state::{AppHandleExt, StateFlags};

    const LONGEST_SAVE: Duration = Duration::from_secs(10);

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
        .recv_timeout(LONGEST_SAVE)
        .map_err(|error| {
            unsaved(format!(
                "Window state saving did not finish, so the update was not installed: {error}"
            ))
        })?
        .map_err(|error| {
            unsaved(format!(
                "Window state could not be saved, so the update was not installed: {error}"
            ))
        })
}

fn record_installing<R: Runtime>(app: &AppHandle<R>, update: &Update) -> Result<(), TrunkError> {
    let data_dir = crate::data_folder::of(app)?;
    let mut coordinator = UpdateState::of(app);
    coordinator.record.installing = Some(
        update
            .version
            .parse()
            .expect("the updater wrote it from a version"),
    );

    record::save(&data_dir, &coordinator.record)
}

fn not_installed(error: &tauri_plugin_updater::Error) -> TrunkError {
    let message = match error {
        tauri_plugin_updater::Error::PreviousAppNotRestored(kept) => format!(
            "The update was not installed, and this copy of Trunk is now at {}. Move it back or install Trunk again before you quit.",
            kept.display()
        ),
        error => format!("The update was not installed: {error}"),
    };

    TrunkError::new(Code::UpdateNotInstalled, message)
}

fn reopen<R: Runtime>(
    app: &AppHandle<R>,
    permit: &UpdatePermit,
    error: &TrunkError,
) -> Result<(), TrunkError> {
    let mut coordinator = UpdateState::of(app);
    app.state::<ActivityState>().recover_install(permit)?;
    if coordinator.record.installing.take().is_some() {
        // A record this leaves behind is settled by the next launch, which finds the old version.
        let _ = crate::data_folder::of(app)
            .and_then(|data_dir| record::save(&data_dir, &coordinator.record));
    }
    coordinator.settle(|offer| (offer, Some(error.message.clone())));
    coordinator.emit(app);
    drop(coordinator);
    resume_after_update(app)?;

    Ok(())
}

fn stale(message: &str) -> TrunkError {
    TrunkError::new(Code::UpdateStale, message)
}

#[cfg(test)]
mod tests;

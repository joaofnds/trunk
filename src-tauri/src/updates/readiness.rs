use std::error::Error;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::{
    Phase, UpdateState, UpdateStatus,
    record::{self, Record},
};
use crate::activity::{Activity, ActivityState};

pub(crate) fn ready<R: Runtime>(app: &AppHandle<R>) -> Result<UpdateStatus, TrunkError> {
    let _activity = Activity::for_app(app)?;
    let mut coordinator = UpdateState::of(app);
    let Some(installing) = coordinator.record.installing.clone() else {
        return Ok(coordinator.status.clone());
    };

    if let Some(error) = &coordinator.startup_error {
        return Err(error.clone());
    }

    if let Err(error) = check_saved_data(app) {
        // Recovery requires quitting. Exit admission closes atomically even while
        // this readiness check owns its lease, before another command can enter.
        let _ = app.state::<ActivityState>().begin_exit();
        coordinator.startup_error = Some(error.clone());
        coordinator.status.phase = Phase::Recovery;
        coordinator.status.message = Some(saved_data_advice(&error));
        coordinator.emit(app);
        return Err(error);
    }

    let current = &app.package_info().version;
    let message = if *current >= installing {
        format!("Trunk was updated to {current}")
    } else {
        format!("Trunk {installing} is not installed. This is version {current}.")
    };

    let data_dir = crate::data_folder::of(app)?;
    record::save(&data_dir, &Record::default())?;
    coordinator.record.installing = None;
    coordinator.settle(Some(message));

    Ok(coordinator.emit(app))
}

pub(super) fn check_saved_data<R: Runtime>(app: &AppHandle<R>) -> Result<(), TrunkError> {
    let prefs = crate::data_folder::of(app)?.join("trunk-prefs.json");
    if prefs.exists() {
        let bytes = std::fs::read(&prefs)
            .map_err(|error| unreadable("Saved preferences could not be read", &error))?;
        serde_json::from_slice::<serde_json::Map<String, serde_json::Value>>(&bytes)
            .map_err(|error| unreadable("Saved preferences could not be verified", &error))?;
    }

    let reviews = crate::data_folder::of_reviews(app)?;
    trunk_review::reviewdb::verify_readable(&reviews)
        .map_err(|error| unreadable("The saved review database could not be verified", &error))
}

pub(super) fn saved_data_advice(error: &TrunkError) -> String {
    format!("{error}. Quit Trunk and recover the saved data before continuing.")
}

fn unreadable(what: &str, why: &dyn Error) -> TrunkError {
    TrunkError::new(Code::UpdateSavedData, format!("{what}: {why}"))
}

#[cfg(test)]
mod tests;

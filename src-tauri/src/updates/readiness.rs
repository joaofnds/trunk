use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::{Code, TrunkError};

use super::{
    UpdateState, UpdateStatus,
    record::{self, Record},
    stage::Stage,
};
use crate::activity::{Activity, ActivityState};
use crate::{data_folder, preferences};

pub(crate) fn ready<R: Runtime>(app: &AppHandle<R>) -> Result<UpdateStatus, TrunkError> {
    let _activity = Activity::for_app(app)?;
    let mut coordinator = UpdateState::of(app);
    let Some(installing) = coordinator.record.installing.clone() else {
        return Ok(coordinator.status());
    };

    if let Stage::Recovery { error, .. } = &coordinator.stage {
        return Err(error.clone());
    }

    if let Err(error) = check_saved_data(app) {
        // Recovery requires quitting. Exit admission closes atomically even while
        // this readiness check owns its lease, before another command can enter.
        let _ = app.state::<ActivityState>().begin_exit();
        coordinator.hold_for_recovery(error.clone());
        coordinator.emit(app);
        return Err(error);
    }

    let current = &app.package_info().version;
    let message = if *current >= installing {
        format!("Trunk was updated to {current}")
    } else {
        format!("Trunk {installing} is not installed. This is version {current}.")
    };

    let data_dir = data_folder::of(app)?;
    record::save(&data_dir, &Record::default())?;
    coordinator.record.installing = None;
    coordinator.settle(|offer| (offer, Some(message)));

    Ok(coordinator.emit(app))
}

pub(super) fn check_saved_data<R: Runtime>(app: &AppHandle<R>) -> Result<(), TrunkError> {
    preferences::verify_readable(&data_folder::of(app)?)
        .map_err(|error| unreadable(format!("Saved preferences {error}")))?;

    trunk_review::reviewdb::verify_readable(&data_folder::of_reviews(app)?).map_err(|error| {
        unreadable(format!(
            "The saved review database could not be verified: {error}"
        ))
    })
}

fn unreadable(why: String) -> TrunkError {
    TrunkError::new(Code::UpdateSavedData, why)
}

#[cfg(test)]
mod tests;

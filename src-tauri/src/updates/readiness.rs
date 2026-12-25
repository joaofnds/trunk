use std::error::Error;

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::environment::Environment;
use trunk_git::error::{Code, TrunkError};

use super::{
    Phase, UpdateState, UpdateStatus, installation,
    record::{self, Intent},
};
use crate::activity::{Activity, ActivityState};

pub(crate) fn ready<R: Runtime>(app: &AppHandle<R>) -> Result<UpdateStatus, TrunkError> {
    let _activity = Activity::for_app(app)?;
    let mut coordinator = UpdateState::of(app);
    let Some(intent) = coordinator.record.intent.clone() else {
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

    let target = installation::installation(&app.state::<Environment>())
        .map(|installation| installation.target);
    let current = &coordinator.status.current_version;
    if !matches_intent(current, target.as_deref(), &intent) {
        coordinator.status.phase = Phase::Recovery;
        coordinator.status.message = Some(format!(
            "The previous update expected version {}. Quit Trunk and install that version or a newer stable release using the same installation method; saved data will be retained.",
            intent.to_version
        ));
        return Ok(coordinator.emit(app));
    }

    let data_dir = crate::data_folder::of(app)?;
    coordinator.record.intent = None;
    if let Err(error) = record::save(&data_dir, &coordinator.record) {
        coordinator.record.intent = Some(intent);
        return Err(error);
    }

    coordinator.settle(Some(
        "Update installed and saved data opened successfully".into(),
    ));

    Ok(coordinator.emit(app))
}

fn matches_intent(version: &str, target: Option<&str>, intent: &Intent) -> bool {
    let (Ok(actual), Ok(expected)) = (
        semver::Version::parse(version),
        semver::Version::parse(&intent.to_version),
    ) else {
        return false;
    };

    actual.pre.is_empty() && actual >= expected && target == Some(intent.target.as_str())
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

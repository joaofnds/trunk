use tauri::{AppHandle, Manager, Runtime};
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;

use super::{
    Coordinator, Phase, UpdateState, feed,
    installation::{self, Installation},
    readiness, record,
};
use crate::activity::ActivityState;

pub fn initialize<R: Runtime>(app: &AppHandle<R>) {
    let mut coordinator = UpdateState::of(app);
    coordinator.status.current_version = app.package_info().version.to_string();
    if let Err(error) = read_installation(app, &mut coordinator) {
        coordinator.status.phase = Phase::Manual;
        coordinator.status.eligible = false;
        coordinator.status.adopted = false;
        coordinator.status.message = Some(error.message);
        return;
    }

    if coordinator.record.intent.is_some() {
        check_unconfirmed_update(app, &mut coordinator);
    }
}

fn read_installation<R: Runtime>(
    app: &AppHandle<R>,
    coordinator: &mut Coordinator,
) -> Result<(), TrunkError> {
    let registry = feed::installed_policies()?;
    coordinator.record = record::load(&crate::commands::resolve_data_dir(app)?)?;
    coordinator.installation = installation::installation(&app.state::<Environment>())
        .filter(|Installation { target, .. }| registry.targets.contains_key(target));
    coordinator.status.eligible = coordinator.installation.is_some();
    coordinator.status.adopted =
        coordinator
            .installation
            .as_ref()
            .is_some_and(|Installation { path, .. }| {
                coordinator.record.adopted_for.as_ref() == Some(path)
            });
    coordinator.status.phase = coordinator.resting_phase();

    Ok(())
}

fn check_unconfirmed_update<R: Runtime>(app: &AppHandle<R>, coordinator: &mut Coordinator) {
    let Err(error) = readiness::check_saved_data(app) else {
        coordinator.status.message = Some("An earlier update has not confirmed a successful launch. Checking saved data before resuming updates.".into());
        return;
    };

    coordinator.status.message = Some(readiness::saved_data_advice(&error));
    coordinator.startup_error = Some(error);
    // Stop normal startup from quarantining a store that readiness
    // just rejected, then mistaking a newly empty store for recovery.
    coordinator.preparation = app.state::<ActivityState>().begin_prepare().ok();
}

#[cfg(test)]
mod tests;

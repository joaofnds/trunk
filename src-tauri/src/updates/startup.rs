use tauri::{AppHandle, Manager, Runtime};
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;

use super::{Coordinator, Phase, UpdateState, feed, installation, readiness, record};
use crate::activity::ActivityState;

pub(crate) fn initialize<R: Runtime>(app: &AppHandle<R>) {
    let mut coordinator = UpdateState::of(app);
    coordinator.status.current_version = app.package_info().version.to_string();
    if let Err(error) = read_installation(app, &mut coordinator) {
        coordinator.status.phase = Phase::Manual;
        coordinator.status.eligible = false;
        coordinator.status.message = Some(error.message);
        return;
    }

    if coordinator.record.installing.is_some()
        && let Err(error) = readiness::check_saved_data(app)
    {
        hold_for_recovery(app, &mut coordinator, error);
    }
}

fn read_installation<R: Runtime>(
    app: &AppHandle<R>,
    coordinator: &mut Coordinator,
) -> Result<(), TrunkError> {
    coordinator.record = record::load(&crate::data_folder::of(app)?)?;
    coordinator.target = installation::target(&app.state::<Environment>())
        .filter(|target| feed::targets().contains(target));
    coordinator.settle(None);

    Ok(())
}

fn hold_for_recovery<R: Runtime>(
    app: &AppHandle<R>,
    coordinator: &mut Coordinator,
    error: TrunkError,
) {
    coordinator.status.phase = Phase::Recovery;
    coordinator.status.message = Some(readiness::saved_data_advice(&error));
    coordinator.startup_error = Some(error);
    // Stop normal startup from quarantining a store that readiness
    // just rejected, then mistaking a newly empty store for recovery.
    coordinator.preparation = app.state::<ActivityState>().begin_prepare().ok();
}

#[cfg(test)]
mod tests;

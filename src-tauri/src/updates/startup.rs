use tauri::{AppHandle, Manager, Runtime};
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;

use super::{Coordinator, UpdateState, feed, installation, readiness, record};
use crate::activity::ActivityState;

pub(crate) fn initialize<R: Runtime>(app: &AppHandle<R>) {
    let mut coordinator = UpdateState::of(app);
    coordinator.current_version = app.package_info().version.to_string();
    if let Err(error) = read_installation(app, &mut coordinator) {
        coordinator.settle(|offer| (offer, Some(error.message)));
        return;
    }

    if coordinator.record.installing.is_some()
        && let Err(error) = readiness::check_saved_data(app)
    {
        coordinator.hold_for_recovery(error);
        drop(coordinator);
        // Stop normal startup from quarantining a store that readiness
        // just rejected, then mistaking a newly empty store for recovery.
        let _ = app.state::<ActivityState>().begin_prepare();
    }
}

fn read_installation<R: Runtime>(
    app: &AppHandle<R>,
    coordinator: &mut Coordinator,
) -> Result<(), TrunkError> {
    coordinator.record = record::load(&crate::data_folder::of(app)?)?;
    coordinator.target = installation::target(&app.state::<Environment>())
        .filter(|target| feed::targets().contains(target));

    Ok(())
}

#[cfg(test)]
mod tests;

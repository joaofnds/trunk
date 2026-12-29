use tauri::Manager;
use trunk_git::error::Code;
use trunk_lib::activity::ActivityState;

use crate::background_fetch::fixtures::harness::Harness;

pub(super) fn prepare_an_update(harness: &Harness) -> Result<(), Code> {
    let activity = harness.app().state::<ActivityState>();
    let token = activity.begin_prepare().map_err(|refused| refused.code)?;
    activity.cancel_prepare(&token).unwrap();

    Ok(())
}

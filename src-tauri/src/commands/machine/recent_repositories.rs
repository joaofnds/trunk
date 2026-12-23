use tauri::State;
use trunk_git::environment::Environment;
use trunk_git::error::TrunkError;

use crate::{app_identity, preferences};

/// The repositories this machine's Trunk lists in its recent picker, as paths here,
/// less the ones it opened on another machine.
///
/// They are read from the Trunk the user runs here, whichever build serves.
///
/// # Errors
///
/// Returns why when the read could not be run to its end.
#[tauri::command]
pub async fn recent_repositories(
    activity: crate::activity::Activity,
    environment: State<'_, Environment>,
) -> Result<Vec<String>, TrunkError> {
    let data = trunk_review::reviewdb::data_dir_for(app_identity::RELEASED, &environment)?;

    activity
        .run_blocking(move || Ok(preferences::recent_repositories(&data)))
        .await
}

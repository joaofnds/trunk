use tauri::State;
use trunk_git::error::{Code, TrunkError};

use super::on_repository::blocking;
use crate::activity::Activity;
use crate::history::blame::{BlameSettingsVersion, settings_version};
use crate::history::press_turn::{Press, in_turn};
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn blame_settings(
    activity: Activity,
    path: RepoPath,
    state: State<'_, RepoState>,
) -> Result<BlameSettingsVersion, TrunkError> {
    let dir = state.snapshot().path_for(&path)?.to_path_buf();

    let reading = {
        let dir = dir.clone();
        blocking(&activity, move || settings_version(&dir))
    };

    in_turn(
        &dir,
        Press {
            doing: "Reading what decides a blame",
            timed_out: Code::BlameTimeout,
        },
        reading,
    )
    .await
}

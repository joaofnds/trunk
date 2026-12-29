use tauri::{AppHandle, Runtime, State};
use trunk_git::error::{Code, TrunkError};
use trunk_git::git_path::GitPath;
use trunk_git::rev_spec::RevSpec;

use crate::commands::on_repository::blocking;
use crate::commands::shown_side::shown_of;
use crate::history::file_history::starts::{FileStart, below, file_starts};
use crate::history::press_turn::{Press, in_turn};
use crate::history::shown_side::Side;
use crate::repo_path::RepoPath;
use crate::state::RepoState;

#[tauri::command]
pub(crate) async fn file_history_starts<R: Runtime>(
    activity: crate::activity::Activity,
    path: RepoPath,
    side: RevSpec,
    file_path: GitPath,
    state: State<'_, RepoState>,
    app: AppHandle<R>,
) -> Result<Vec<FileStart>, TrunkError> {
    let side = Side::try_from(side)?;
    let dir = state.snapshot().path_for(&path)?.to_path_buf();

    let starts = async {
        let shown = shown_of(&activity, &path, &dir, side, &app).await?;
        let below = {
            let dir = dir.clone();
            blocking(&activity, move || below(&dir, shown, &file_path)).await?
        };
        file_starts(&dir, below).await
    };

    in_turn(
        &dir,
        Press {
            doing: "Finding where this file's history starts",
            timed_out: Code::FileHistoryTimeout,
        },
        starts,
    )
    .await
}

use tauri::{AppHandle, Manager, Runtime};
use trunk_git::error::TrunkError;

use super::on_repository;
use crate::activity::Activity;
use crate::operation::{Conclusion, Sequencer};
use crate::repo_path::RepoPath;
use crate::state::RepoState;

/// Continue `sequencer`'s operation. Without a message, a resolution that needs one is
/// reported before the graph is read, since nothing in the repository changes.
pub(super) async fn continue_operation<R: Runtime>(
    sequencer: Sequencer,
    activity: &Activity,
    app: &AppHandle<R>,
    path: RepoPath,
    message: Option<String>,
) -> Result<Conclusion, TrunkError> {
    if message.is_none() {
        let state = app.state::<RepoState>();
        let needs_message = on_repository::run(activity, &state, path.clone(), move |repo| {
            sequencer.needs_message(repo)
        })
        .await?;
        if needs_message {
            return Ok(Conclusion::NeedsMessage);
        }
    }

    on_repository::change(activity, app, path, move |repo| {
        sequencer.conclude(repo, message.as_deref())
    })
    .await
}

//! What a command on a view's lines reads from the arguments the window names them by.

use std::path::Path;

use tauri::{AppHandle, Runtime};
use trunk_git::error::{Code, TrunkError};
use trunk_git::shown_file::ShownFile;

use super::on_repository::blocking;
use crate::activity::Activity;
use crate::shown_side::{Side, shown_commit};

/// The version id a view says it drew, when it says one.
///
/// # Errors
///
/// Returns `invalid_oid` when `shown_id` is not an object id.
pub(super) fn shown_id_of(shown_id: Option<&str>) -> Result<Option<git2::Oid>, TrunkError> {
    shown_id
        .map(|id| {
            git2::Oid::from_str(id)
                .map_err(|_| TrunkError::new(Code::InvalidOid, format!("Not an object id: {id}")))
        })
        .transpose()
}

/// The file `side` shows: a stash or a review's snapshot where the commit it names
/// is one, read from the repository at `dir` that the window opened as `path`.
///
/// # Errors
///
/// Returns what the review store and [`shown_commit`] return.
pub(super) async fn shown_of<R: Runtime>(
    activity: &Activity,
    path: &str,
    dir: &Path,
    side: Side,
    app: &AppHandle<R>,
) -> Result<ShownFile, TrunkError> {
    match side {
        Side::Shown(shown) => Ok(shown),
        Side::Commit(oid) => {
            let provenance = super::review::provenance(activity, app, path, oid).await?;
            let dir = dir.to_path_buf();
            blocking(activity, move || shown_commit(&dir, oid, provenance)).await
        }
    }
}

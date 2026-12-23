use tauri::{AppHandle, Manager, Runtime};
use trunk_git::blob_reader::read_file_at;
use trunk_git::error::TrunkError;

use super::Asset;
use crate::state::RepoState;

/// The bytes the asset URL `uri` names, from a repository open here, and the type they
/// are served as.
///
/// # Errors
///
/// Returns `bad_uri` when the URL does not parse or omits a parameter,
/// `invalid_rev` when its `rev` is not a revision token, `not_open` when it
/// names no open repository, and whatever reading the file at that revision
/// returns.
///
/// # Panics
///
/// Panics when the lock on the open repositories is poisoned.
pub(crate) fn read<R: Runtime>(
    app: &AppHandle<R>,
    uri: &str,
) -> Result<(Vec<u8>, &'static str), TrunkError> {
    let asset = Asset::parse(uri)?;
    let repo = app.state::<RepoState>().snapshot().open(&asset.repo)?;
    let bytes = read_file_at(&repo, &asset.path, &asset.rev)?;

    Ok((bytes, asset.mime()))
}

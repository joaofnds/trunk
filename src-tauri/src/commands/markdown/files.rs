use trunk_git::blob_reader::{RevSpec, read_file_at_inner};
use trunk_git::error::TrunkError;

use crate::asset::Asset;
use crate::state::{OpenRepos, RepoState};

/// A file's raw bytes at `rev`.
///
/// Resolves `repo_path` to its open repo, then reads `file_path` at `rev`.
///
/// # Errors
///
/// Returns `not_open` when `repo_path` names no open repository, and whatever
/// reading the file at that revision returns.
pub fn read_file_at_from_state(
    repo_path: &str,
    file_path: &str,
    rev: &RevSpec,
    state_map: &OpenRepos,
) -> Result<Vec<u8>, TrunkError> {
    let repo = state_map.open(repo_path)?;
    read_file_at_inner(&repo, file_path, rev)
}

/// Serve a `trunk-asset://` URL as bytes plus a MIME type.
///
/// Backs the custom protocol handler wired in lib.rs, reading the file as the
/// rendered diff does, so the working-tree path-escape guard applies to images
/// too.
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
/// Panics when one of the shared state locks it takes is poisoned.
pub fn resolve_trunk_asset<R: tauri::Runtime>(
    app: &tauri::AppHandle<R>,
    uri: &str,
) -> Result<(Vec<u8>, &'static str), TrunkError> {
    use tauri::Manager;
    let asset = Asset::parse(uri)?;
    let state = app.state::<RepoState>();
    let state_map = state.snapshot();
    let bytes = read_file_at_from_state(&asset.repo, &asset.path, &asset.rev, &state_map)?;
    Ok((bytes, asset.mime()))
}

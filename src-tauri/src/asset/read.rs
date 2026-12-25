use tauri::{AppHandle, Manager, Runtime};
use trunk_git::blob_reader::read_file_at;
use trunk_git::error::TrunkError;

use super::Asset;
use crate::state::RepoState;

pub(crate) fn read<R: Runtime>(
    app: &AppHandle<R>,
    uri: &str,
) -> Result<(Vec<u8>, &'static str), TrunkError> {
    let asset = Asset::parse(uri)?;
    let repo = app.state::<RepoState>().snapshot().open(&asset.repo)?;
    let bytes = read_file_at(&repo, &asset.path, &asset.rev)?;

    Ok((bytes, asset.mime()))
}

use crate::error::TrunkError;
use crate::git_path::GitPath;
use crate::index_entry::index_entry;

pub(super) fn stage_entry(
    index: &mut git2::Index,
    path: &GitPath,
    object: Option<(git2::Oid, git2::FileMode)>,
) -> Result<(), TrunkError> {
    index.remove_path(path.as_path()?)?;
    let Some((id, mode)) = object else {
        return Ok(());
    };

    Ok(index.add(&index_entry(path.as_bytes(), id, mode.into()))?)
}

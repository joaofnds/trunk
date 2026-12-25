use std::path::Path;

use trunk_git::error::TrunkError;
use trunk_git::index_entry::index_entry;

/// Puts `object` in the index as the resolution of `path`, or no entry at all where the
/// file was deleted.
pub(super) fn stage_entry(
    index: &mut git2::Index,
    path: &str,
    object: Option<(git2::Oid, git2::FileMode)>,
) -> Result<(), TrunkError> {
    index.remove_path(Path::new(path))?;
    let Some((id, mode)) = object else {
        return Ok(());
    };

    Ok(index.add(&index_entry(path.as_bytes(), id, mode.into()))?)
}

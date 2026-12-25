use git2::{FileMode, IndexConflict, Repository};
use trunk_git::error::TrunkError;
use trunk_git::file_mode;

/// The mode that stages a working file `on_disk` as the resolution of `conflict`. A link
/// or an executable bit the disk cannot hold is taken from the conflict instead.
pub(super) fn mode_to_stage(
    repo: &Repository,
    conflict: &IndexConflict,
    on_disk: FileMode,
) -> Result<FileMode, TrunkError> {
    if !file_mode::is_regular_file(on_disk.into()) {
        return Ok(on_disk);
    }

    let side = conflict.our.as_ref().or(conflict.their.as_ref());
    let is_recorded_as = |mode: FileMode| side.is_some_and(|side| side.mode == u32::from(mode));
    let config = repo.config()?;
    if is_recorded_as(FileMode::Link) && !file_mode::disk_keeps_links(&config)? {
        return Ok(FileMode::Link);
    }

    if file_mode::disk_keeps_executable_bits(&config)? {
        return Ok(on_disk);
    }

    Ok(if is_recorded_as(FileMode::BlobExecutable) {
        FileMode::BlobExecutable
    } else {
        FileMode::Blob
    })
}

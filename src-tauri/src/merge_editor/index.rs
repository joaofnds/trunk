use std::fs::File;
use std::io;
use std::path::Path;

use trunk_git::error::{Code, TrunkError};

#[cfg(target_os = "macos")]
mod workspace;

/// Hold the actual Git lock before refreshing the index, including while a
/// private libgit2 index is serialized. The lock file itself stays empty.
pub(super) fn index_lock(
    repo: &git2::Repository,
    path: &Path,
) -> Result<tempfile::TempPath, TrunkError> {
    let mut lock_path = path.as_os_str().to_owned();
    lock_path.push(".lock");
    let mut options = File::options();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(&lock_path).map_err(|error| {
        if error.kind() == io::ErrorKind::AlreadyExists {
            stage_error("Another Git operation holds the index lock. Retry after it finishes.")
        } else {
            stage_error(error)
        }
    })?;
    let lock = tempfile::TempPath::try_from_path(lock_path).map_err(stage_error)?;
    repo.index()?.read(true)?;
    Ok(lock)
}

pub(super) fn publish_index(
    repo: &git2::Repository,
    index_path: &Path,
    update: impl FnOnce(&mut git2::Index) -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    let workspace = index_workspace(index_path)?;
    write_index(repo, index_path, workspace.as_ref(), update)
}

pub(super) fn write_index(
    repo: &git2::Repository,
    index_path: &Path,
    directory: &Path,
    update: impl FnOnce(&mut git2::Index) -> Result<(), TrunkError>,
) -> Result<(), TrunkError> {
    let shadow = directory.join("index");
    let mut source = File::open(index_path).map_err(stage_error)?;
    let metadata = source.metadata().map_err(stage_error)?;
    {
        let mut copy = File::create_new(&shadow).map_err(stage_error)?;
        io::copy(&mut source, &mut copy).map_err(stage_error)?;
        copy.set_modified(metadata.modified().map_err(stage_error)?)
            .map_err(stage_error)?;
    }
    // An index belongs to one repository, and the shadow is gone once this returns, so the
    // caller's repository keeps the index it has.
    let owner = git2::Repository::open(repo.path())?;
    let mut index = git2::Index::open(&shadow)?;
    owner.set_index(&mut index)?;
    update(&mut index)?;
    index.write().map_err(stage_error)?;

    #[cfg(target_os = "macos")]
    {
        // libgit2 replaces the shadow on write, so apply the original index access rules now.
        let serialized = File::options()
            .write(true)
            .open(&shadow)
            .map_err(stage_error)?;
        trunk_git::macos_metadata::copy_file_access(trunk_git::macos_metadata::AccessCopy {
            from: &source,
            to: &serialized,
        })
        .map_err(stage_error)?;
    }
    #[cfg(not(target_os = "macos"))]
    std::fs::set_permissions(&shadow, metadata.permissions()).map_err(stage_error)?;
    std::fs::rename(shadow, index_path).map_err(stage_error)
}

pub(super) fn index_workspace(index_path: &Path) -> Result<impl AsRef<Path>, TrunkError> {
    #[cfg(target_os = "macos")]
    {
        workspace::Workspace::new(index_path).map_err(stage_error)
    }
    #[cfg(not(target_os = "macos"))]
    {
        let mut builder = tempfile::Builder::new();
        builder.prefix("trunk-merge-index-");
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            builder.permissions(std::fs::Permissions::from_mode(0o700));
        }
        let parent = index_path
            .parent()
            .ok_or_else(|| stage_error("Missing index directory."))?;
        builder.tempdir_in(parent).map_err(stage_error)
    }
}

pub(super) fn stage_entry(
    index: &mut git2::Index,
    path: &str,
    object: Option<(git2::Oid, u32)>,
) -> Result<(), TrunkError> {
    index.remove_path(Path::new(path))?;
    let Some((id, mode)) = object else {
        return Ok(());
    };
    index.add(&trunk_git::index_entry::index_entry(
        path.as_bytes(),
        id,
        mode,
    ))?;
    Ok(())
}

pub(super) fn stage_error(error: impl std::fmt::Display) -> TrunkError {
    TrunkError::new(
        Code::StageFailed,
        format!("Could not stage the resolution. {error}"),
    )
}

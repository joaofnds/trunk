//! Reads of working-tree files that follow no link below the working directory.
//!
//! Each opens every part of the path relative to a directory handle and reads from
//! the handle it ends at, so a rename cannot swap the checked object.

use super::working_tree_file::WorkingTreeFile;
use crate::error::{Code, TrunkError};
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, OpenOptions};
use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::Path;

/// Read a regular working-tree file without following links below the workdir.
///
/// Unlike `read_working_tree_file`, this operation is for current-file pins,
/// where following an in-repository link could expose ignored or Git-internal
/// content. It opens each component relative to a directory handle and reads
/// from the final admitted handle, so a rename cannot swap the checked object.
///
/// # Errors
///
/// Returns `not_found` for an invalid or missing path, for a refused link and for a
/// final object that is not a regular file, `bare_repo` when the repository has no
/// workdir, and `io_error` for other filesystem failures.
pub fn read_working_tree_file_without_links(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<WorkingTreeFile, TrunkError> {
    let path = ValidatedRelativePath::parse(file_path)?;
    read_validated_working_tree_file(repo, &path).map(WorkingTreeFile::classify)
}

/// What a bounded read of a working-tree path found.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BoundedRead {
    /// The raw bytes of a regular file within the limit.
    Bytes(Vec<u8>),
    /// A regular file over the limit, never read whole.
    OverLimit,
    /// A symbolic link, left unfollowed.
    Link,
}

/// The raw bytes of a regular working-tree file up to `limit`.
///
/// It reads without following links, as [`read_working_tree_file_without_links`]
/// does, and leaves the bytes unclassified. The line origin decides binary by the
/// rule the diff views follow, which a NUL byte alone does not settle.
///
/// # Errors
///
/// As [`read_working_tree_file_without_links`].
pub(crate) fn read_working_tree_bytes_without_links(
    repo: &git2::Repository,
    file_path: &str,
    limit: u64,
) -> Result<BoundedRead, TrunkError> {
    let path = ValidatedRelativePath::parse(file_path)?;
    let directory = open_parent(repo, &path)?;
    let is_link = directory
        .symlink_metadata(path.file_name)
        .is_ok_and(|metadata| metadata.file_type().is_symlink());
    if is_link {
        return Ok(BoundedRead::Link);
    }
    let mut bytes = Vec::new();
    open_regular_file(&directory, &path)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| io_error(path.input, error))?;
    Ok(if bytes.len() as u64 <= limit {
        BoundedRead::Bytes(bytes)
    } else {
        BoundedRead::OverLimit
    })
}

/// The bytes of a regular file when a diff omitted changes such as whitespace.
///
/// Git already decided whether to show text. Accept only the blob the patch
/// names, since a later edit above the hunk can change its syntax context.
#[must_use]
pub fn working_tree_diff_source(
    repo: &git2::Repository,
    file_path: &str,
    expected: git2::Oid,
) -> Option<Vec<u8>> {
    let path = ValidatedRelativePath::parse(file_path).ok()?;
    let bytes = read_validated_working_tree_file(repo, &path).ok()?;

    (git2::Oid::hash_object(git2::ObjectType::Blob, &bytes).ok()? == expected).then_some(bytes)
}

/// Read a current-file path only when the index records it as a regular file.
///
/// # Errors
///
/// Returns `not_found` when the path is not an admissible index path or its
/// index entry is absent or non-regular. Filesystem errors come from
/// [`read_working_tree_file_without_links`].
pub fn read_tracked_working_tree_file(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<WorkingTreeFile, TrunkError> {
    let path = ValidatedRelativePath::parse(file_path)?;
    let index = repo.index().map_err(|_| not_found(file_path))?;
    if index
        .get_path(path.as_path(), 0)
        .is_none_or(|entry| entry.mode & 0o170_000 != 0o100_000)
    {
        return Err(not_found(file_path));
    }

    read_validated_working_tree_file(repo, &path).map(WorkingTreeFile::classify)
}

/// A path whose every part is a plain name, so none can lead out of the
/// repository by itself.
pub(super) struct ValidatedRelativePath<'a> {
    pub(super) input: &'a str,
    pub(super) parents: Vec<&'a OsStr>,
    pub(super) file_name: &'a OsStr,
}

impl<'a> ValidatedRelativePath<'a> {
    pub(super) fn parse(input: &'a str) -> Result<Self, TrunkError> {
        if input.is_empty() || input.contains('\0') {
            return Err(not_found(input));
        }

        let mut names = Vec::new();
        for component in Path::new(input).components() {
            let std::path::Component::Normal(name) = component else {
                return Err(not_found(input));
            };
            names.push(name);
        }
        let Some(file_name) = names.pop() else {
            return Err(not_found(input));
        };

        Ok(Self {
            input,
            parents: names,
            file_name,
        })
    }

    fn as_path(&self) -> &Path {
        Path::new(self.input)
    }
}

fn read_validated_working_tree_file(
    repo: &git2::Repository,
    path: &ValidatedRelativePath<'_>,
) -> Result<Vec<u8>, TrunkError> {
    let directory = open_parent(repo, path)?;
    let mut file = open_regular_file(&directory, path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|error| io_error(path.input, error))?;
    Ok(bytes)
}

pub(super) fn open_parent(
    repo: &git2::Repository,
    path: &ValidatedRelativePath<'_>,
) -> Result<Dir, TrunkError> {
    let workdir = repo.workdir().ok_or_else(|| {
        TrunkError::new(Code::BareRepo, "cannot read working tree of a bare repo")
    })?;
    let mut directory = Dir::open_ambient_dir(workdir, cap_std::ambient_authority())
        .map_err(|error| io_error(path.input, error))?;

    for parent in &path.parents {
        directory = directory
            .open_dir_nofollow(parent)
            .map_err(|error| path_open_error(path.input, error))?;
    }

    Ok(directory)
}

pub(super) fn open_regular_file(
    directory: &Dir,
    path: &ValidatedRelativePath<'_>,
) -> Result<cap_std::fs::File, TrunkError> {
    let file = directory
        .open_with(path.file_name, &no_link_open_options())
        .map_err(|error| path_open_error(path.input, error))?;
    let metadata = file
        .metadata()
        .map_err(|error| io_error(path.input, error))?;
    if metadata.file_type().is_symlink() {
        return Err(not_found(path.input));
    }

    if !metadata.is_file() {
        return Err(TrunkError::new(
            Code::NotFound,
            format!("not a regular file: {}", path.input),
        ));
    }

    Ok(file)
}

pub(super) fn no_link_open_options() -> OpenOptions {
    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.nonblock(true);
    options
}

fn path_open_error(file_path: &str, error: io::Error) -> TrunkError {
    if matches!(
        error.kind(),
        io::ErrorKind::NotFound | io::ErrorKind::NotADirectory
    ) || is_refused_link(&error)
    {
        not_found(file_path)
    } else {
        io_error(file_path, error)
    }
}

#[cfg(unix)]
fn is_refused_link(error: &io::Error) -> bool {
    error.raw_os_error() == Some(libc::ELOOP)
}

#[cfg(windows)]
fn is_refused_link(error: &io::Error) -> bool {
    error.raw_os_error()
        == Some(windows_sys::Win32::Foundation::ERROR_STOPPED_ON_SYMLINK.cast_signed())
}

fn not_found(file_path: &str) -> TrunkError {
    TrunkError::new(Code::NotFound, format!("file is unavailable: {file_path}"))
}

pub(super) fn io_error(file_path: &str, error: io::Error) -> TrunkError {
    TrunkError::new(Code::IoError, format!("{file_path}: {error}"))
}

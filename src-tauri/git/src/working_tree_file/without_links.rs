use super::WorkingTreeFile;
use crate::error::{Code, TrunkError};
use crate::file_mode;
use crate::filter_list::{ALLOW_UNSAFE, FilterList};
use crate::widen;
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, File, OpenOptions};
use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::Path;

/// Following an in-repository link could expose ignored or Git-internal content.
///
/// Each component is opened relative to a directory handle and the bytes are read from
/// the final admitted handle, so a rename cannot swap the checked object.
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

/// A link gives the path it holds, which is what git records for one.
pub(crate) fn read_working_tree_bytes_or_link(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<Vec<u8>, TrunkError> {
    let path = ValidatedRelativePath::parse(file_path)?;
    let directory = open_parent(repo, &path)?;
    if is_link(&directory, &path) {
        return read_link(&directory, &path);
    }

    read_regular_file(&directory, &path)
}

#[derive(Debug, PartialEq, Eq)]
pub(crate) enum BoundedRead {
    Bytes(Vec<u8>),
    OverLimit,
    Link,
}

/// The bytes are left unclassified, since the line origin decides binary by the rule the
/// diff views follow, which a NUL byte alone does not settle.
pub(crate) fn read_working_tree_bytes_without_links(
    repo: &git2::Repository,
    file_path: &str,
    limit: u64,
) -> Result<BoundedRead, TrunkError> {
    let path = ValidatedRelativePath::parse(file_path)?;
    let directory = open_parent(repo, &path)?;
    if is_link(&directory, &path) {
        return Ok(BoundedRead::Link);
    }

    let mut bytes = Vec::new();
    open_regular_file(&directory, &path)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|error| io_error(path.input, error))?;

    Ok(if widen::size(bytes.len()) <= limit {
        BoundedRead::Bytes(bytes)
    } else {
        BoundedRead::OverLimit
    })
}

/// Accept only the blob the patch names, since a later edit above the hunk can change its
/// syntax context.
#[must_use]
pub fn working_tree_diff_source(
    repo: &git2::Repository,
    file_path: &str,
    expected: git2::Oid,
) -> Option<Vec<u8>> {
    let path = ValidatedRelativePath::parse(file_path).ok()?;
    let raw = read_validated_working_tree_file(repo, &path).ok()?;
    let text = FilterList::load(repo, file_path, ALLOW_UNSAFE)
        .ok()?
        .apply(&raw)
        .ok()?;

    (git2::Oid::hash_object(git2::ObjectType::Blob, &text).ok()? == expected).then_some(text)
}

/// # Errors
///
/// Returns `not_found` when the path is not an admissible index path or its
/// index entry is absent or non-regular, and the git error when the index will not
/// read. Filesystem errors come from [`read_working_tree_file_without_links`].
pub fn read_tracked_working_tree_file(
    repo: &git2::Repository,
    file_path: &str,
) -> Result<WorkingTreeFile, TrunkError> {
    let path = ValidatedRelativePath::parse(file_path)?;
    let index = repo.index()?;
    if index
        .get_path(path.as_path(), 0)
        .is_none_or(|entry| !file_mode::is_regular_file(entry.mode))
    {
        return Err(not_found(file_path));
    }

    read_validated_working_tree_file(repo, &path).map(WorkingTreeFile::classify)
}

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

    read_regular_file(&directory, path)
}

fn read_regular_file(
    directory: &Dir,
    path: &ValidatedRelativePath<'_>,
) -> Result<Vec<u8>, TrunkError> {
    let mut file = open_regular_file(directory, path)?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|error| io_error(path.input, error))?;

    Ok(bytes)
}

fn is_link(directory: &Dir, path: &ValidatedRelativePath<'_>) -> bool {
    directory
        .symlink_metadata(path.file_name)
        .is_ok_and(|metadata| metadata.file_type().is_symlink())
}

pub(super) fn read_link(
    directory: &Dir,
    path: &ValidatedRelativePath<'_>,
) -> Result<Vec<u8>, TrunkError> {
    let target = directory
        .read_link_contents(path.file_name)
        .map_err(|error| io_error(path.input, error))?;

    Ok(target.as_os_str().as_encoded_bytes().to_vec())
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
) -> Result<File, TrunkError> {
    open_regular_file_with(directory, path, &no_link_open_options())
}

pub(super) fn open_regular_file_with(
    directory: &Dir,
    path: &ValidatedRelativePath<'_>,
    options: &OpenOptions,
) -> Result<File, TrunkError> {
    let file = directory
        .open_with(path.file_name, options)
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

#[cfg(all(test, unix))]
mod tests;

use super::without_links::{ValidatedRelativePath, io_error, open_regular_file};
use crate::error::{Code, TrunkError};
use cap_fs_ext::{DirExt, MetadataExt};
use cap_std::fs::{Dir, Metadata};
use std::io::{self, Read};
use std::path::Path;

const LINK_MODE: u32 = 0o120_000;
const SUBMODULE_MODE: u32 = 0o160_000;
const FILE_MODE: u32 = 0o100_644;
const EXECUTABLE_MODE: u32 = 0o100_755;

/// The working bytes and filesystem identity that a Mark Resolved confirmation covers.
/// A missing path represents a deletion. A link carries its target bytes.
pub struct ResolutionFile {
    pub bytes: Vec<u8>,
    pub mode: u32,
    pub device: u64,
    pub inode: u64,
    pub permissions: u32,
}

impl ResolutionFile {
    const fn deleted() -> Self {
        Self {
            bytes: Vec::new(),
            mode: 0,
            device: 0,
            inode: 0,
            permissions: 0,
        }
    }

    fn of(bytes: Vec<u8>, mode: u32, metadata: &Metadata) -> Self {
        Self {
            bytes,
            mode,
            device: metadata.dev(),
            inode: metadata.ino(),
            permissions: permissions(metadata),
        }
    }

    /// # Errors
    ///
    /// Refuses linked parents and working entries Git cannot stage as a file.
    pub fn read(repo: &git2::Repository, input: &str) -> Result<Self, TrunkError> {
        let path = ValidatedRelativePath::parse(input)?;
        let root = repo
            .workdir()
            .ok_or_else(|| TrunkError::new(Code::NoWorkdir, "Bare repository"))?;
        let root_directory = Dir::open_ambient_dir(root, cap_std::ambient_authority())
            .map_err(|error| io_error(input, error))?;
        let parent = path
            .parents
            .iter()
            .try_fold(root_directory, |parent, name| {
                parent.open_dir_nofollow(name)
            });
        let Some(parent) = present(input, parent)? else {
            return Ok(Self::deleted());
        };
        let Some(metadata) = present(input, parent.symlink_metadata(path.file_name))? else {
            return Ok(Self::deleted());
        };

        if metadata.is_symlink() {
            read_link(&parent, &path, &metadata)
        } else if metadata.is_dir() {
            read_submodule(&parent, &path, &root.join(input))
        } else {
            read_file(&parent, &path)
        }
    }
}

/// What `found` holds, or `None` where there is nothing at the path.
fn present<T>(input: &str, found: io::Result<T>) -> Result<Option<T>, TrunkError> {
    match found {
        Ok(found) => Ok(Some(found)),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(io_error(input, error)),
    }
}

fn read_link(
    parent: &Dir,
    path: &ValidatedRelativePath<'_>,
    metadata: &Metadata,
) -> Result<ResolutionFile, TrunkError> {
    let target = parent
        .read_link_contents(path.file_name)
        .map_err(|error| io_error(path.input, error))?;
    let bytes = target.as_os_str().as_encoded_bytes().to_vec();

    Ok(ResolutionFile::of(bytes, LINK_MODE, metadata))
}

/// A directory stands for the commit the repository inside it is on.
fn read_submodule(
    parent: &Dir,
    path: &ValidatedRelativePath<'_>,
    directory: &Path,
) -> Result<ResolutionFile, TrunkError> {
    let opened = parent
        .open_dir_nofollow(path.file_name)
        .map_err(|error| io_error(path.input, error))?;
    let nested = git2::Repository::open_ext(
        directory,
        git2::RepositoryOpenFlags::NO_SEARCH,
        std::iter::empty::<&Path>(),
    )?;
    let commit = nested.head()?.peel_to_commit()?.id();
    let metadata = opened
        .dir_metadata()
        .map_err(|error| io_error(path.input, error))?;

    Ok(ResolutionFile::of(
        commit.as_bytes().to_vec(),
        SUBMODULE_MODE,
        &metadata,
    ))
}

fn read_file(parent: &Dir, path: &ValidatedRelativePath<'_>) -> Result<ResolutionFile, TrunkError> {
    let mut file = open_regular_file(parent, path)?;
    let metadata = file
        .metadata()
        .map_err(|error| io_error(path.input, error))?;
    let mut bytes = Vec::new();
    file.read_to_end(&mut bytes)
        .map_err(|error| io_error(path.input, error))?;
    let mode = if is_executable(&metadata) {
        EXECUTABLE_MODE
    } else {
        FILE_MODE
    };

    Ok(ResolutionFile::of(bytes, mode, &metadata))
}

#[cfg(unix)]
fn permissions(metadata: &Metadata) -> u32 {
    cap_std::fs::PermissionsExt::mode(&metadata.permissions())
}

#[cfg(not(unix))]
fn permissions(metadata: &Metadata) -> u32 {
    u32::from(metadata.permissions().readonly())
}

#[cfg(unix)]
fn is_executable(metadata: &Metadata) -> bool {
    permissions(metadata) & 0o100 != 0
}

#[cfg(not(unix))]
const fn is_executable(_: &Metadata) -> bool {
    false
}

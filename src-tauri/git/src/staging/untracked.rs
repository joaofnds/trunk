use super::{git_path, stale_hunk};
use crate::error::TrunkError;
#[cfg(windows)]
use cap_fs_ext::MetadataExt;
#[cfg(unix)]
use cap_fs_ext::OpenOptionsSyncExt;
use cap_fs_ext::{DirExt, FollowSymlinks, OpenOptionsFollowExt};
use cap_std::fs::{Dir, Metadata, OpenOptions};
#[cfg(unix)]
use cap_std::fs::{DirBuilder, DirBuilderExt, MetadataExt, PermissionsExt};
use git2::{DiffFile, FileMode, ObjectType, Oid, Repository};
use std::ffi::OsStr;
use std::io::{self, Read};
use std::path::Path;

pub(super) struct Entry<'a> {
    parent: Dir,
    path: &'a Path,
    name: &'a OsStr,
    before: Metadata,
    #[cfg(windows)]
    reader: cap_std::fs::File,
}

fn same_file(first: &Metadata, second: &Metadata) -> bool {
    first.dev() == second.dev()
        && first.ino() == second.ino()
        && first.len() == second.len()
        && first.file_type() == second.file_type()
        && first.permissions() == second.permissions()
        && first.modified().ok() == second.modified().ok()
}

fn stable_during_diff(first: &Metadata, second: &Metadata) -> bool {
    #[cfg(unix)]
    if (first.ctime(), first.ctime_nsec()) != (second.ctime(), second.ctime_nsec()) {
        return false;
    }

    same_file(first, second)
}

fn mode(metadata: &Metadata) -> FileMode {
    if metadata.is_symlink() {
        return FileMode::Link;
    }

    if !metadata.is_file() {
        return FileMode::Unreadable;
    }

    #[cfg(unix)]
    if metadata.permissions().mode() & 0o100 != 0 {
        return FileMode::BlobExecutable;
    }

    FileMode::Blob
}

fn raw_blob(parent: &Dir, name: &OsStr, expected: &Metadata) -> io::Result<Oid> {
    let changed = || io::Error::other("File changed during discard");
    let metadata = parent.symlink_metadata(name)?;
    if !same_file(expected, &metadata) {
        return Err(changed());
    }

    if metadata.is_symlink() {
        let target = parent.read_link_contents(name)?;
        return Oid::hash_object(ObjectType::Blob, target.as_os_str().as_encoded_bytes())
            .map_err(io::Error::other);
    }

    let mut options = OpenOptions::new();
    options.read(true).follow(FollowSymlinks::No);
    #[cfg(unix)]
    options.nonblock(true);
    let file = parent.open_with(name, &options)?;
    if !same_file(expected, &file.metadata()?) {
        return Err(changed());
    }

    hash_file(file, expected.len())
}

fn hash_file(file: impl Read, len: u64) -> io::Result<Oid> {
    let mut bytes = Vec::new();
    file.take(len.saturating_add(1)).read_to_end(&mut bytes)?;
    if bytes.len() as u64 != len {
        return Err(io::Error::other("File changed during discard"));
    }

    Oid::hash_object(ObjectType::Blob, &bytes).map_err(io::Error::other)
}

fn open_parent(repo: &Repository, path: &Path) -> io::Result<Dir> {
    let root = repo
        .workdir()
        .ok_or_else(|| io::Error::other("No working tree"))?;
    let mut parent = Dir::open_ambient_dir(root, cap_std::ambient_authority())?;
    for component in path
        .parent()
        .ok_or_else(|| io::Error::other("Missing parent"))?
    {
        parent = parent.open_dir_nofollow(component)?;
    }

    Ok(parent)
}

#[cfg(windows)]
fn stable_read_options() -> OpenOptions {
    use cap_std::fs::OpenOptionsExt;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OPEN_REPARSE_POINT, FILE_SHARE_READ,
    };
    // Open the link itself even when it points at a directory.
    let mut options = OpenOptions::new();
    options
        .read(true)
        .follow(FollowSymlinks::No)
        .share_mode(FILE_SHARE_READ)
        .custom_flags(FILE_FLAG_OPEN_REPARSE_POINT | FILE_FLAG_BACKUP_SEMANTICS);
    options
}

impl<'a> Entry<'a> {
    pub(super) fn before_diff(repo: &Repository, raw: &'a [u8]) -> Result<Self, TrunkError> {
        let stale = || stale_hunk(raw);
        let path = git_path(raw)?;
        let name = path.file_name().ok_or_else(stale)?;
        let parent = open_parent(repo, path).map_err(|_| stale())?;
        // Windows timestamps alone cannot distinguish two equal-length
        // saves. Hold the original open without write sharing until the
        // verified deletion handle takes over. Its open requires delete sharing.
        #[cfg(windows)]
        let reader = {
            use cap_std::fs::OpenOptionsExt;
            use windows_sys::Win32::Storage::FileSystem::{FILE_SHARE_DELETE, FILE_SHARE_READ};
            let mut options = stable_read_options();
            options.share_mode(FILE_SHARE_READ | FILE_SHARE_DELETE);
            parent.open_with(name, &options).map_err(failed)?
        };
        #[cfg(windows)]
        let before = reader.metadata().map_err(failed)?;
        #[cfg(unix)]
        let before = parent.symlink_metadata(name).map_err(|_| stale())?;

        Ok(Self {
            parent,
            path,
            name,
            before,
            #[cfg(windows)]
            reader,
        })
    }

    pub(super) fn discard(self, repo: &Repository, file: &DiffFile<'_>) -> Result<(), TrunkError> {
        let raw = self.path.as_os_str().as_encoded_bytes();
        let stale = || stale_hunk(raw);
        // Git compares cleaned content. Match the directory entry across
        // that read, then check the raw bytes again at removal.
        if file.id().is_zero()
            || file.path_bytes() != Some(raw)
            || (self.before.is_file() && self.before.len() != file.size())
            || mode(&self.before) != file.mode()
        {
            return Err(stale());
        }

        let blob = raw_blob(&self.parent, self.name, &self.before).map_err(|_| stale())?;
        let after = self
            .parent
            .symlink_metadata(self.name)
            .map_err(|_| stale())?;
        if !stable_during_diff(&self.before, &after) {
            return Err(stale());
        }

        self.remove(repo, blob)
    }

    #[cfg(windows)]
    fn remove(self, repo: &Repository, blob: Oid) -> Result<(), TrunkError> {
        use cap_std::fs::OpenOptionsExt;
        use std::os::windows::io::AsRawHandle;
        use windows_sys::Win32::Storage::FileSystem::{
            DELETE, FILE_DISPOSITION_INFO, FILE_GENERIC_READ, FileDispositionInfo,
            SetFileInformationByHandle,
        };

        // Deny competing writers and renames. Delete through the verified
        // handle so there is no second lookup of a replaceable name.
        let mut options = stable_read_options();
        options.access_mode(FILE_GENERIC_READ | DELETE);
        let parent = open_parent(repo, self.path).map_err(failed)?;
        let file = parent.open_with(self.name, &options).map_err(failed)?;
        if !same_file(&self.before, &file.metadata().map_err(failed)?) {
            return Err(stale_hunk(self.path.as_os_str().as_encoded_bytes()));
        }
        drop(self.reader);
        let current = if self.before.is_symlink() {
            raw_blob(&parent, self.name, &self.before)
        } else {
            hash_file(&file, self.before.len())
        };
        if current.ok() != Some(blob) {
            return Err(stale_hunk(self.path.as_os_str().as_encoded_bytes()));
        }

        let disposition = FILE_DISPOSITION_INFO { DeleteFile: true };
        // SAFETY: the handle stays open and the pointer and size describe
        // the live FILE_DISPOSITION_INFO for this synchronous call.
        let ok = unsafe {
            SetFileInformationByHandle(
                file.as_raw_handle(),
                FileDispositionInfo,
                std::ptr::from_ref(&disposition).cast(),
                size_of::<FILE_DISPOSITION_INFO>() as u32,
            )
        };
        if ok == 0 {
            return Err(failed(io::Error::last_os_error()));
        }
        Ok(())
    }

    #[cfg(unix)]
    fn remove(self, repo: &Repository, blob: Oid) -> Result<(), TrunkError> {
        let key = Oid::hash_object(ObjectType::Blob, self.name.as_encoded_bytes())?;
        let directory = format!(".trunk-discard-{key}");
        let original = OsStr::new("original");
        let saved = self.path.with_file_name(&directory).join(original);
        let mut builder = DirBuilder::new();
        builder.mode(0o700);

        self.parent
            .create_dir_with(&directory, &builder)
            .map_err(|error| {
                if error.kind() == io::ErrorKind::AlreadyExists {
                    return TrunkError::new(
                        "line_apply_failed",
                        format!(
                            "Check {} for a previous discard before retrying.",
                            saved.display()
                        ),
                    );
                }

                failed(error)
            })?;
        let private = self.parent.open_dir_nofollow(&directory).map_err(failed)?;
        if let Err(error) = self.isolate(&private, original) {
            private.remove_open_dir().map_err(failed)?;
            return Err(failed(error));
        }

        let result = self.remove_if_unchanged(repo, &private, original, blob);
        if let Err(error) = &result
            && move_without_replacing(&private, original, &self.parent, self.name).is_err()
        {
            return Err(TrunkError::new(
                "line_apply_failed",
                format!(
                    "{} The displaced file is preserved at {}.",
                    error.message,
                    saved.display()
                ),
            ));
        }

        private.remove_open_dir().map_err(failed)?;

        result
    }

    #[cfg(unix)]
    fn isolate(&self, private: &Dir, original: &OsStr) -> io::Result<()> {
        #[cfg(target_os = "macos")]
        crate::macos_metadata::privatize_new_directory(&private.try_clone()?.into_std_file())?;

        move_without_replacing(&self.parent, self.name, private, original)
    }

    #[cfg(unix)]
    fn remove_if_unchanged(
        &self,
        repo: &Repository,
        private: &Dir,
        original: &OsStr,
        blob: Oid,
    ) -> Result<(), TrunkError> {
        let parent = self.parent.dir_metadata().map_err(failed)?;
        let current = open_parent(repo, self.path).and_then(|dir| dir.dir_metadata());
        if !current.is_ok_and(|dir| dir.dev() == parent.dev() && dir.ino() == parent.ino())
            || raw_blob(private, original, &self.before).ok() != Some(blob)
        {
            return Err(stale_hunk(self.path.as_os_str().as_encoded_bytes()));
        }

        private.remove_file(original).map_err(failed)
    }
}

#[cfg(unix)]
fn move_without_replacing(
    from: &Dir,
    original: &OsStr,
    into: &Dir,
    name: &OsStr,
) -> io::Result<()> {
    use rustix::fs::{RenameFlags, renameat_with};
    renameat_with(from, original, into, name, RenameFlags::NOREPLACE).map_err(Into::into)
}

fn failed(error: io::Error) -> TrunkError {
    TrunkError::new("line_apply_failed", error.to_string())
}

//! On Darwin even a renamed file can receive saves through a previous open.
use super::Entry;
use cap_std::fs::Dir;
use git2::Repository;
use std::ffi::OsStr;
use std::io;
use std::path::Path;

pub(super) fn discard_file(
    repo: &Repository,
    parent: &Dir,
    path: &Path,
    name: &OsStr,
) -> io::Result<()> {
    match unlink_if_idle(parent, name) {
        // Older kernels reject AT_NODELETEBUSY. Move the file out of reach
        // before checking its open handles, just as for a hunk discard.
        Err(error) if error.raw_os_error() == Some(libc::EINVAL) => {
            discard_isolated(repo, parent, path, name)
        }
        result => result,
    }
}

fn discard_isolated(repo: &Repository, parent: &Dir, path: &Path, name: &OsStr) -> io::Result<()> {
    let entry = Entry {
        parent: parent.try_clone()?,
        path,
        name,
        before: parent.symlink_metadata(name)?,
    };
    let (private, saved) = entry.displace()?;
    entry
        .remove_isolated(repo, private, &saved, None)
        .map_err(|error| io::Error::other(error.message))
}

pub(super) fn unlink_if_idle(parent: &Dir, name: &OsStr) -> io::Result<()> {
    use rustix::fs::{AtFlags, unlinkat};
    // Darwin <sys/fcntl.h>, not yet exposed by rustix.
    const AT_NODELETEBUSY: AtFlags = AtFlags::from_bits_retain(0x4000);
    unlinkat(parent, name, AT_NODELETEBUSY).map_err(|error| discard_error(error.into()))
}

fn discard_error(error: io::Error) -> io::Error {
    if error.kind() == io::ErrorKind::ResourceBusy {
        return io::Error::new(error.kind(), "Close the file and try discarding it again.");
    }
    error
}

pub(super) fn require_only_open(file: &cap_std::fs::File) -> io::Result<()> {
    use std::os::fd::AsRawFd;

    // XNU bsd/sys/fsctl.h defines _IOWR('A', 21, uint32_t) outside the SDK.
    // An unsupported check must leave the displaced file recoverable.
    const FSIOC_FD_ONLY_OPEN_ONCE: libc::c_ulong = 0xc004_4115;
    unsafe extern "C" {
        fn ffsctl(
            fd: libc::c_int,
            cmd: libc::c_ulong,
            data: *mut libc::c_void,
            options: libc::c_uint,
        ) -> libc::c_int;
    }

    let mut value = 0_u32;
    // SAFETY: the descriptor and the selector's writable u32 argument
    // remain live for the duration of this synchronous call.
    let result = unsafe {
        ffsctl(
            file.as_raw_fd(),
            FSIOC_FD_ONLY_OPEN_ONCE,
            (&raw mut value).cast(),
            0,
        )
    };
    if result == 0 {
        return Ok(());
    }
    Err(discard_error(io::Error::last_os_error()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn without_guarded_unlink_the_open_file_is_restored_and_can_be_discarded_after_close() {
        let (dir, repo) = crate::test_repo::fixture();
        let path = Path::new("draft");
        let draft = dir.path().join(path);
        fs::write(&draft, "shown").unwrap();
        let reader = fs::File::open(&draft).unwrap();
        let parent = crate::staging::discard::open_parent(&repo, path).unwrap();
        let discard = || discard_isolated(&repo, &parent, path, path.as_os_str());

        assert!(discard().is_err());
        assert_eq!(fs::read(&draft).unwrap(), b"shown");
        drop(reader);
        discard().unwrap();
        assert!(!draft.exists());
    }
}

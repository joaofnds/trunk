//! On Darwin even a renamed file can receive saves through a previous open.
use cap_std::fs::Dir;
use std::ffi::OsStr;
use std::io;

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
    use super::super::{DiscardBatch, EmptyParent};
    use std::fs;
    use std::path::Path;

    #[test]
    fn an_untracked_file_opened_after_selection_can_be_discarded_after_close() {
        let (dir, repo) = crate::test_repo::fixture();
        let path = Path::new("draft");
        let draft = dir.path().join(path);
        fs::write(&draft, "shown").unwrap();
        let inspect = || DiscardBatch::inspect(&repo, [path]).unwrap();
        let mut first = inspect();
        let reader = fs::File::open(&draft).unwrap();

        assert!(first.remove_untracked(path, EmptyParent::Keep).is_err());
        assert_eq!(fs::read(&draft).unwrap(), b"shown");
        drop(reader);
        inspect().remove_untracked(path, EmptyParent::Keep).unwrap();
        assert!(!draft.exists());
    }
}

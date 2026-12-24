use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

/// Makes a named pipe at `path`, where opening either end waits for the other.
pub(crate) fn make_fifo(path: &Path) {
    let path = std::ffi::CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: `path` is a NUL-terminated string that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
}

use std::ffi::CString;
use std::os::unix::ffi::OsStrExt as _;
use std::path::Path;

/// # Panics
///
/// When the system will not make it.
pub fn make_fifo(path: &Path) {
    let path = CString::new(path.as_os_str().as_bytes()).unwrap();
    // SAFETY: `path` is a NUL-terminated string that outlives the call.
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
}

//! A filter that changes nothing and applies to every file a diff reads.
//!
//! libgit2 maps a working-tree file into memory to diff it, unless a filter applies to
//! the file, and touching the map after the file was shortened ends the process with
//! SIGBUS. With a filter, libgit2 reads the file into memory of its own.

use std::ffi::{CStr, c_char, c_int, c_uint, c_void};
use std::path::Path;
use std::ptr;
use std::sync::{Mutex, PoisonError};

use libgit2_sys::{GIT_PASSTHROUGH, git_repository, git_repository_workdir, git_writestream};

use crate::error::TrunkError;
use crate::filter_list::{ALLOW_UNSAFE, TO_ODB};

/// libgit2's `git_filter`, with the callbacks this filter leaves out as null pointers.
#[repr(C)]
struct RawFilter {
    version: c_uint,
    attributes: *const c_char,
    initialize: *const c_void,
    shutdown: *const c_void,
    check: unsafe extern "C" fn(
        *mut Self,
        *mut *mut c_void,
        *const RawFilterSource,
        *const *const c_char,
    ) -> c_int,
    apply: *const c_void,
    stream: unsafe extern "C" fn(
        *mut *mut git_writestream,
        *mut Self,
        *mut *mut c_void,
        *const RawFilterSource,
        *mut git_writestream,
    ) -> c_int,
    cleanup: *const c_void,
}

/// libgit2's opaque `git_filter_source`.
#[repr(C)]
struct RawFilterSource {
    _private: [u8; 0],
}

/// `GIT_FILTER_VERSION`.
const FILTER_VERSION: c_uint = 1;
/// The last filter libgit2 runs, so the text goes on to libgit2 itself. It frees every
/// stream a filter hands back, and only its own allows that twice.
const LAST: c_int = c_int::MIN;
/// libgit2's `DIFF_MAX_FILESIZE`. It shows a larger file as binary without opening it,
/// unless the `diff` attribute calls it text, but it hashes one to see whether it
/// changed, and only without a filter does it hash a piece at a time.
const LARGEST_FILE_SHOWN: u64 = 512 * 1024 * 1024;

// From libgit2's `include/git2/sys/filter.h`, which libgit2-sys does not declare. The
// compiler cannot check these, or `RawFilter`, against a libgit2 bump, so the tests
// of the two diffs are their guard.
unsafe extern "C" {
    fn git_filter_register(name: *const c_char, filter: *mut RawFilter, priority: c_int) -> c_int;
    fn git_filter_source_repo(source: *const RawFilterSource) -> *mut git_repository;
    fn git_filter_source_path(source: *const RawFilterSource) -> *const c_char;
    fn git_filter_source_mode(source: *const RawFilterSource) -> c_int;
    fn git_filter_source_flags(source: *const RawFilterSource) -> u32;
}

/// Registers the filter once for the process, which every repository in it shares.
pub(super) fn register() -> Result<(), TrunkError> {
    static REGISTERED: Mutex<bool> = Mutex::new(false);

    let mut registered = REGISTERED.lock().unwrap_or_else(PoisonError::into_inner);
    if !*registered {
        register_filter()?;
        *registered = true;
    }
    drop(registered);

    Ok(())
}

fn register_filter() -> Result<(), TrunkError> {
    let filter = Box::into_raw(Box::new(RawFilter {
        version: FILTER_VERSION,
        attributes: ptr::null(),
        initialize: ptr::null(),
        shutdown: ptr::null(),
        check: applies_to_a_diff,
        apply: ptr::null(),
        stream: pass_on,
        cleanup: ptr::null(),
    }));
    // SAFETY: both diffs hold an open repository, so libgit2 is initialised. It keeps
    // `filter` for the life of the process, and nothing frees or moves it once it is
    // registered.
    let code = unsafe { git_filter_register(c"trunk-read-into-memory".as_ptr(), filter, LAST) };
    if code < 0 {
        let error = git2::Error::last_error(code);
        // SAFETY: libgit2 refused the filter and kept no pointer to it.
        drop(unsafe { Box::from_raw(filter) });
        return Err(error.into());
    }

    Ok(())
}

unsafe extern "C" fn applies_to_a_diff(
    _filter: *mut RawFilter,
    _payload: *mut *mut c_void,
    source: *const RawFilterSource,
    _attributes: *const *const c_char,
) -> c_int {
    // SAFETY: libgit2 passes a source that is valid for this call.
    let applies = unsafe { is_read_by_a_diff(source) && !is_too_large_to_show(source) };

    if applies { 0 } else { GIT_PASSTHROUGH }
}

/// # Safety
///
/// `source` is one libgit2 handed to the filter, valid for the call.
unsafe fn is_read_by_a_diff(source: *const RawFilterSource) -> bool {
    // SAFETY: the caller's.
    let (mode, flags) = unsafe {
        (
            git_filter_source_mode(source),
            git_filter_source_flags(source),
        )
    };

    mode == TO_ODB && flags & ALLOW_UNSAFE != 0
}

/// # Safety
///
/// `source` is one libgit2 handed to the filter, valid for the call.
unsafe fn is_too_large_to_show(source: *const RawFilterSource) -> bool {
    // SAFETY: the caller's. libgit2 keeps the working tree's path as long as the
    // repository and the file's path as long as the source, and both end in a NUL. Only
    // a bare repository has a null working tree, and no diff reads one there.
    let (root, file) = unsafe {
        let root = git_repository_workdir(git_filter_source_repo(source));
        let file = git_filter_source_path(source);
        if root.is_null() || file.is_null() {
            return false;
        }
        (CStr::from_ptr(root), CStr::from_ptr(file))
    };

    path_of(root)
        .join(path_of(file))
        .symlink_metadata()
        .is_ok_and(|found| found.len() > LARGEST_FILE_SHOWN)
}

#[cfg(unix)]
fn path_of(raw: &CStr) -> &Path {
    use std::os::unix::ffi::OsStrExt;

    Path::new(std::ffi::OsStr::from_bytes(raw.to_bytes()))
}

/// libgit2 spells every path in UTF-8 here, so a name that is not is no file's.
#[cfg(not(unix))]
fn path_of(raw: &CStr) -> &Path {
    Path::new(raw.to_str().unwrap_or_default())
}

unsafe extern "C" fn pass_on(
    out: *mut *mut git_writestream,
    _filter: *mut RawFilter,
    _payload: *mut *mut c_void,
    _source: *const RawFilterSource,
    next: *mut git_writestream,
) -> c_int {
    // SAFETY: libgit2 passes a place for the stream, and `next` outlives the filtering.
    unsafe { *out = next };

    0
}

#[cfg(test)]
mod tests;

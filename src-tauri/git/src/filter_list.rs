use std::ffi::{CString, c_char, c_int};
use std::ptr;

use git2::{Binding, Repository};
use libgit2_sys::{git_blob, git_buf, git_buf_dispose, git_repository};

use crate::error::{Code, TrunkError};
use crate::git_path::GitPath;

#[repr(C)]
struct RawFilterList {
    _private: [u8; 0],
}

/// `GIT_FILTER_TO_ODB` of `git_filter_mode_t`.
pub(crate) const TO_ODB: c_int = 1;
/// `GIT_FILTER_ALLOW_UNSAFE`. libgit2's diff passes it (`diff_file.c`), and without it
/// `core.safecrlf` makes the clean of an irreversible file fail.
pub(crate) const ALLOW_UNSAFE: u32 = 1;

// From libgit2's `include/git2/filter.h`, which libgit2-sys does not declare. The
// compiler cannot check these against a libgit2 bump, so the fixture tests in
// `working_text.rs`, which compare the result with the user's git, are their guard.
unsafe extern "C" {
    fn git_filter_list_load(
        filters: *mut *mut RawFilterList,
        repo: *mut git_repository,
        blob: *mut git_blob,
        path: *const c_char,
        mode: c_int,
        flags: u32,
    ) -> c_int;
    fn git_filter_list_apply_to_buffer(
        out: *mut git_buf,
        filters: *mut RawFilterList,
        input: *const c_char,
        in_len: usize,
    ) -> c_int;
    fn git_filter_list_free(filters: *mut RawFilterList);
}

/// libgit2 loads a null list for a path no filter applies to.
pub(crate) struct FilterList(*mut RawFilterList);

impl FilterList {
    pub(crate) fn load(
        repo: &Repository,
        path: &GitPath,
        options: u32,
    ) -> Result<Self, TrunkError> {
        let Ok(path) = CString::new(path.as_bytes()) else {
            return Err(TrunkError::new(
                Code::InvalidPath,
                "a path cannot hold a NUL byte",
            ));
        };

        let mut list = ptr::null_mut();
        // SAFETY: `repo.raw()` is a live repository for the borrow, `path` outlives the
        // call, a null blob is allowed, and libgit2 writes `list` only on success.
        let code = unsafe {
            git_filter_list_load(
                &raw mut list,
                repo.raw(),
                ptr::null_mut(),
                path.as_ptr(),
                TO_ODB,
                options,
            )
        };
        if code < 0 {
            return Err(git2::Error::last_error(code).into());
        }

        Ok(Self(list))
    }

    #[cfg(test)]
    pub(crate) const fn is_empty(&self) -> bool {
        self.0.is_null()
    }

    pub(crate) fn apply(&self, raw: &[u8]) -> Result<Vec<u8>, TrunkError> {
        if self.0.is_null() {
            return Ok(raw.to_vec());
        }

        let mut out = git_buf {
            ptr: ptr::null_mut(),
            reserved: 0,
            size: 0,
        };
        // SAFETY: the list is live until `self` drops, `raw` is valid for its length,
        // and `out` starts as libgit2's empty buffer.
        let code = unsafe {
            git_filter_list_apply_to_buffer(&raw mut out, self.0, raw.as_ptr().cast(), raw.len())
        };
        let text = if code < 0 || out.ptr.is_null() {
            Vec::new()
        } else {
            // SAFETY: on success libgit2 filled `out` with `size` initialised bytes.
            unsafe { std::slice::from_raw_parts(out.ptr.cast::<u8>(), out.size) }.to_vec()
        };
        // SAFETY: `out` was filled by libgit2 or is still empty, and is disposed once.
        unsafe { git_buf_dispose(&raw mut out) };
        if code < 0 {
            return Err(git2::Error::last_error(code).into());
        }

        Ok(text)
    }
}

impl Drop for FilterList {
    fn drop(&mut self) {
        // SAFETY: the list came from `git_filter_list_load` and is freed once. libgit2
        // accepts a null list.
        unsafe { git_filter_list_free(self.0) };
    }
}

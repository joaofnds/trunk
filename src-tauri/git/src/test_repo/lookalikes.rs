#[cfg(not(target_os = "macos"))]
use std::ffi::OsStr;
#[cfg(not(target_os = "macos"))]
use std::fs;
#[cfg(not(target_os = "macos"))]
use std::os::unix::ffi::OsStrExt as _;

use super::{TestRepository, stage};

/// A name git holds and APFS refuses.
pub(crate) const NOT_UTF8: &[u8] = b"name-\xff";

/// Another file's name, which reads as [`NOT_UTF8`] does once that one is shown as text.
pub(crate) const READS_THE_SAME: &str = r"name-\xff";

/// A new file staged under each name. The one that is not UTF-8 is in the index alone, so
/// the working tree has it deleted.
pub(crate) fn both_staged() -> TestRepository {
    let repository = TestRepository::builder()
        .with_file("anchor", "base")
        .with_commit("base")
        .build();
    stage(&repository.repo(), &[(READS_THE_SAME, "keep staged")]);
    repository.stage_only_in_the_index(NOT_UTF8, b"raw");

    repository
}

/// A new file on disk under each name.
#[cfg(not(target_os = "macos"))]
pub(crate) fn both_untracked() -> TestRepository {
    let repository = TestRepository::new_empty();
    repository.write(READS_THE_SAME, "new");
    write_the_name_that_is_not_utf8(&repository, "new");

    repository
}

#[cfg(not(target_os = "macos"))]
pub(crate) fn write_the_name_that_is_not_utf8(repository: &TestRepository, content: &str) {
    fs::write(
        repository.repo_path().join(OsStr::from_bytes(NOT_UTF8)),
        content,
    )
    .unwrap();
}

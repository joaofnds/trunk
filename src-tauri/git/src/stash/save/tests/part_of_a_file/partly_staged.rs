#[cfg(unix)]
use std::path::Path;

use crate::error::Code;
use crate::stash::save_staged;
use crate::stash::tests::fixture::stashes;
use crate::test_repo::TestRepository;

pub(super) fn committed(content: &str) -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", content)
        .with_commit("Initial commit")
        .build()
}

#[cfg(unix)]
pub(super) fn executable_bits(file: &Path) -> u32 {
    use std::os::unix::fs::PermissionsExt as _;

    file.metadata().unwrap().permissions().mode() & 0o111
}

pub(super) fn assert_refused_naming(repository: &TestRepository, file: &str) {
    let refused = save_staged(&repository.repo(), "wip").unwrap_err();

    assert_eq!(refused.code, Code::CannotSeparateChanges);
    assert_eq!(
        refused.message,
        format!(
            "Cannot separate staged and unstaged changes in {file}. Commit or discard the unstaged changes to these files, then stash."
        )
    );
    assert_eq!(stashes(repository), []);
}

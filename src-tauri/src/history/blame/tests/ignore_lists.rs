use std::path::Path;

use git2::Repository;
use trunk_git::test_repo::{by, commit_files_as, head_commit};

pub(super) fn reformatted(repo: &Repository) -> git2::Oid {
    commit_files_as(
        repo,
        &[("retry.ts", Some("a\nb  \nc\n"))],
        &by("Mia", 100),
        "Retry",
    );
    commit_files_as(
        repo,
        &[("retry.ts", Some("a\nb\nc\n"))],
        &by("Leo", 200),
        "Format",
    );

    head_commit(repo)
}

pub(super) fn list(dir: &Path, name: &str, commit: git2::Oid) {
    std::fs::write(dir.join(name), format!("{commit}\n")).unwrap();
}

pub(super) fn configure_list(repo: &Repository, name: &str) {
    repo.config()
        .unwrap()
        .set_str("blame.ignoreRevsFile", name)
        .unwrap();
}

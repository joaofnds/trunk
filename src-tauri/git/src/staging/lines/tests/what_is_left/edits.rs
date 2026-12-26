use std::fs;

use git2::Repository;
use tempfile::TempDir;

use crate::staging::lines::tests::on_disk::write_executable;
use crate::test_lines::numbered;
use crate::test_repo::{commit_files, fixture};

pub(super) fn edited(content: &str) -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some(&numbered(&[])))]);
    fs::write(dir.path().join("a"), content).unwrap();

    (dir, repo)
}

pub(super) fn rewritten_beside_a_line_with_spaces_added() -> String {
    numbered(&[10]).replace("line 25\n", "line 25   \n")
}

pub(super) fn made_executable_and_rewritten() -> (TempDir, Repository) {
    let (dir, repo) = edited(&numbered(&[]));
    write_executable(dir.path(), "a", &numbered(&[10]));

    (dir, repo)
}

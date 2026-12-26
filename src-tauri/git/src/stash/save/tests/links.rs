use std::ffi::OsStr;
use std::fs;
use std::os::unix::ffi::OsStrExt as _;
use std::os::unix::fs::symlink;
use std::path::Path;

use crate::error::Code;
use crate::stash::save_staged;
use crate::stash::tests::fixture::newest;
use crate::test_repo::histories::one_commit;
use crate::test_repo::{HeldMode, TestRepository, by, commit_index, stage, stage_link, stage_path};

/// HEAD holds `file.txt` as a link to `target`.
fn with_a_link_to(target: impl AsRef<Path>) -> TestRepository {
    let repository = one_commit();
    let link = repository.repo_path().join("file.txt");
    fs::remove_file(&link).unwrap();
    symlink(target, link).unwrap();
    let repo = repository.repo();
    stage_path(&repo, "file.txt");
    commit_index(&repo, &by("Mia", 100), "make it a link");

    repository
}

fn target_of(repository: &TestRepository) -> std::path::PathBuf {
    fs::read_link(repository.repo_path().join("file.txt")).unwrap()
}

#[test]
fn puts_back_the_link_head_holds() {
    let repository = with_a_link_to("first");
    stage_link(&repository.repo(), "file.txt", "second");

    save_staged(&repository.repo(), "wip").unwrap();

    assert_eq!(target_of(&repository), Path::new("first"));
    repository.assert_stash_content(newest(&repository), "file.txt", "second");
}

#[test]
fn puts_back_a_link_whose_target_is_not_utf_8() {
    let target = OsStr::from_bytes(b"caf\xe9.txt");
    let repository = with_a_link_to(target);
    stage_link(&repository.repo(), "file.txt", "second");

    save_staged(&repository.repo(), "wip").unwrap();

    assert_eq!(target_of(&repository), target);
}

#[test]
fn puts_back_the_link_a_staged_file_replaced() {
    let repository = with_a_link_to("target");
    fs::remove_file(repository.repo_path().join("file.txt")).unwrap();
    stage(&repository.repo(), &[("file.txt", "a file again\n")]);

    save_staged(&repository.repo(), "wip").unwrap();

    assert_eq!(target_of(&repository), Path::new("target"));
    repository.assert_status_clean();
}

#[test]
fn puts_back_the_file_a_staged_link_replaced() {
    let repository = one_commit();
    stage_link(&repository.repo(), "file.txt", "target");

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("file.txt", "hello");
    repository.assert_status_clean();
}

#[test]
fn never_writes_through_a_link_it_could_not_remove() {
    let repository = TestRepository::builder()
        .with_file("locked/file.txt", "committed\n")
        .with_file("victim.txt", "never staged\n")
        .with_commit("Initial commit")
        .build();
    stage_link(&repository.repo(), "locked/file.txt", "../victim.txt");
    let folder = repository.repo_path().join("locked");
    let locked = HeldMode::new(&folder, 0o500, 0o755);

    let refused = save_staged(&repository.repo(), "wip").unwrap_err();

    drop(locked);
    assert_eq!(refused.code, Code::StashIncomplete);
    repository.assert_file_content("victim.txt", "never staged\n");
}

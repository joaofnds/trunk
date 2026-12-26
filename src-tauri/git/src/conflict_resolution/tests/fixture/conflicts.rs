use std::path::Path;

use git2::IndexEntry;

use crate::test_repo::{RepositoryBuilder, TestRepository, conflict};

const BASE: i32 = 1;
const INCOMING: i32 = 3;

/// A merge of `feature` into `main` that stopped on `file.txt`, which holds
/// `main content` on one side and `feature content` on the other.
pub(in super::super) fn conflicted_file() -> TestRepository {
    TestRepository::builder()
        .with_a_conflict_over("file.txt")
        .build()
}

/// `file.txt` in conflict, with these for its base, its current and its incoming side.
pub(in super::super) fn conflicted_between(versions: [&str; 3]) -> TestRepository {
    let repository = TestRepository::new_empty();
    conflict(&repository.repo(), "file.txt", versions);

    repository
}

/// One merge that stopped on every one of `paths`.
pub(in super::super) fn conflicted_files(paths: &[&str]) -> TestRepository {
    let mut builder = TestRepository::builder();
    commit_each(&mut builder, paths, "base");
    builder.with_branch("feature").checkout("feature");
    commit_each(&mut builder, paths, "theirs");
    builder.checkout("main");
    commit_each(&mut builder, paths, "ours");

    builder.with_conflict("feature").build()
}

fn commit_each(builder: &mut RepositoryBuilder<TestRepository>, paths: &[&str], text: &str) {
    for path in paths {
        builder.with_file(path, text);
    }
    builder.with_commit(text);
}

pub(in super::super) fn deleted_on_the_incoming_side() -> TestRepository {
    TestRepository::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_removed_file("file.txt")
        .with_commit("Delete the file")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build()
}

/// Gives all three versions of `file.txt` in the index this mode.
pub(in super::super) fn record_every_side_as(repository: &TestRepository, mode: u32) {
    for stage in 1..=3 {
        rewrite_stage(repository, stage, |entry| entry.mode = mode);
    }
}

pub(in super::super) fn record_the_base_as(repository: &TestRepository, mode: u32) {
    rewrite_stage(repository, BASE, |entry| entry.mode = mode);
}

pub(in super::super) fn replace_the_incoming_side(repository: &TestRepository, content: &[u8]) {
    let id = repository.repo().blob(content).unwrap();

    rewrite_stage(repository, INCOMING, |entry| entry.id = id);
}

fn rewrite_stage(repository: &TestRepository, stage: i32, change: impl FnOnce(&mut IndexEntry)) {
    let mut index = repository.repo().index().unwrap();
    let mut entry = index.get_path(Path::new("file.txt"), stage).unwrap();
    change(&mut entry);

    index.add(&entry).unwrap();
    index.write().unwrap();
}

use trunk_git::test_repo::{RepositoryBuilder, delete_loose_object};

use crate::common::context::TestContext;

pub(crate) fn lines(text: &str) -> Vec<String> {
    text.split('\n').map(str::to_owned).collect()
}

/// Rewrites the conflict's two sides in the index as `mode`, standing in for a
/// merge of two branches that each hold a symbolic link or a submodule there.
pub(crate) fn record_both_sides_as(ctx: &TestContext, file_path: &str, mode: u32) {
    const STAGE_SHIFT: u16 = 12;
    let repo = ctx.repo();
    let mut index = repo.index().unwrap();
    for stage in 1..=3_u16 {
        let entry = index
            .get_path(std::path::Path::new(file_path), i32::from(stage))
            .unwrap();
        let flags = (entry.flags & !(0b11 << STAGE_SHIFT)) | (stage << STAGE_SHIFT);
        index
            .add(&git2::IndexEntry {
                mode,
                flags,
                ..entry
            })
            .unwrap();
    }
    index.write().unwrap();
}

pub(crate) fn conflicted_file() -> TestContext {
    TestContext::builder()
        .with_file("file.txt", "hello")
        .with_file("other.txt", "untouched")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build()
}

/// What `file.txt` holds on each side of a merge and where the two branches parted.
pub(crate) struct Versions<'a> {
    pub(crate) base: &'a str,
    pub(crate) ours: &'a str,
    pub(crate) theirs: &'a str,
}

/// A repository merging `feature` into `main`, stopped on `file.txt`.
pub(crate) fn conflicted_between(versions: &Versions<'_>) -> TestContext {
    TestContext::builder()
        .with_file("file.txt", versions.base)
        .with_commit("base")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", versions.theirs)
        .with_commit("feature")
        .checkout("main")
        .with_file("file.txt", versions.ours)
        .with_commit("main")
        .with_conflict("feature")
        .build()
}

/// A merge stopped on every one of `paths`, each changed on both sides.
pub(crate) fn conflicted_files(paths: &[&str]) -> TestContext {
    let mut builder = TestContext::builder();
    write_to_each(&mut builder, paths, "original");
    builder.with_commit("base").with_branch("topic");
    builder.checkout("topic");
    write_to_each(&mut builder, paths, "theirs");
    builder.with_commit("topic").checkout("main");
    write_to_each(&mut builder, paths, "ours");

    builder.with_commit("main").with_conflict("topic").build()
}

fn write_to_each(builder: &mut RepositoryBuilder<TestContext>, paths: &[&str], text: &str) {
    for path in paths {
        builder.with_file(path, text);
    }
}

/// Leaves `text` in the working tree's `file.txt` as `core.autocrlf` checks it out.
pub(crate) fn check_out_with_carriage_returns(ctx: &TestContext, text: &str) {
    std::fs::write(ctx.repo_path().join("file.txt"), text.replace('\n', "\r\n")).unwrap();
}

pub(crate) fn conflicted_binary_file() -> TestContext {
    TestContext::builder()
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeBASE")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeTHEM")
        .with_commit("Feature commit")
        .checkout("main")
        .with_binary_file("image.png", b"\x89PNG\r\n\x1a\n\x00\x00\xff\xfeOURS")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build()
}

pub(crate) fn deleted_on_the_incoming_side() -> TestContext {
    TestContext::builder()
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

pub(crate) fn lose_the_incoming_side(ctx: &TestContext, file_path: &str) {
    const INCOMING: i32 = 3;
    let index = ctx.repo().index().unwrap();
    let side = index
        .get_path(std::path::Path::new(file_path), INCOMING)
        .unwrap();

    delete_loose_object(&ctx.repo(), side.id);
}

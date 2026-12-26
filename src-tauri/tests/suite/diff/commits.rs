use trunk_git::error::Code;
use trunk_git::status::Change;
use trunk_lib::file_diff::DiffOrigin;

use crate::common::context::TestContext;

#[test]
fn a_commits_diff_shows_the_line_it_replaced_and_the_line_it_wrote() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello\n")
        .with_commit("Initial commit")
        .with_file("README.md", "modified\n")
        .with_commit("Second commit")
        .build();

    let repo = ctx.repo();
    let head_oid = repo.head().unwrap().target().unwrap().to_string();
    drop(repo);

    let diff = ctx.diff_commit_file(&head_oid, "README.md").unwrap();

    let lines: Vec<(DiffOrigin, &str)> = diff
        .hunks
        .iter()
        .flat_map(|hunk| &hunk.lines)
        .map(|line| (line.origin, line.content.trim_end()))
        .collect();
    assert_eq!(
        lines,
        [(DiffOrigin::Delete, "hello"), (DiffOrigin::Add, "modified")]
    );
}

#[test]
fn a_root_commit_shows_its_file_as_added() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();

    let repo = ctx.repo();
    let mut revwalk = repo.revwalk().unwrap();
    revwalk.push_head().unwrap();
    let root_oid = revwalk
        .filter_map(std::result::Result::ok)
        .find(|&id| repo.find_commit(id).is_ok_and(|c| c.parent_count() == 0))
        .expect("no root commit found");
    let root_oid_str = root_oid.to_string();
    drop(repo);

    let file = ctx.diff_commit_file(&root_oid_str, "README.md").unwrap();

    assert_eq!(file.status, Some(Change::New));
}

#[test]
fn a_file_of_a_commit_that_does_not_exist_is_refused() {
    let ctx = TestContext::new_empty();

    let refused = ctx.diff_commit_file(&"0".repeat(40), "missing.rs");

    assert_eq!(
        refused.map_err(|error| error.code).err(),
        Some(Code::GitNotFound)
    );
}

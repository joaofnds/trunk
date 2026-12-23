mod common;

use common::context::TestContext;
use trunk_git::mid_operation::has_unmerged_paths;
use trunk_git::ref_map::build_ref_map;
use trunk_git::types::{RefLabel, RefType};

#[test]
fn ref_map_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .merge("feature")
        .build();

    let mut repo = ctx.repo();
    let map = build_ref_map(&mut repo);
    assert!(
        map.values().flatten().any(|r| r.is_head),
        "expected at least one ref with is_head == true"
    );
}

#[test]
fn ref_map_stash() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("feature.txt", "feature work")
        .with_commit("Feature commit")
        .checkout("main")
        .merge("feature")
        .with_stash(Some("test stash"))
        .build();

    let mut repo = ctx.repo();
    let map = build_ref_map(&mut repo);
    assert!(
        map.values()
            .flatten()
            .any(|r| matches!(r.ref_type, RefType::Stash)),
        "expected at least one RefLabel with ref_type == Stash"
    );
}

const LOSSY: &str = "caf\u{FFFD}";

/// Writes branches whose names hold a byte that is not UTF-8 straight into
/// `packed-refs`, at HEAD's commit, since neither git2's API nor a macOS file name
/// accepts one.
fn pack_branches_not_utf8(repo: &git2::Repository, names: &[&[u8]]) {
    let tip = repo.head().unwrap().target().unwrap();
    let mut lines = Vec::new();
    for name in names {
        lines.extend_from_slice(format!("{tip} ").as_bytes());
        lines.extend_from_slice(name);
        lines.push(b'\n');
    }
    std::fs::write(repo.path().join("packed-refs"), lines).unwrap();
}

fn labels_named(repo: &mut git2::Repository, short_name: &str) -> Vec<RefLabel> {
    build_ref_map(repo)
        .into_values()
        .flatten()
        .filter(|label| label.short_name == short_name)
        .collect()
}

#[test]
fn ref_map_names_a_branch_that_is_not_utf8_with_the_bad_bytes_replaced() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let mut repo = ctx.repo();
    pack_branches_not_utf8(&repo, &[b"refs/heads/caf\xe9"]);

    let labels = labels_named(&mut repo, LOSSY);

    assert_eq!(
        labels
            .iter()
            .map(|label| label.name.as_str())
            .collect::<Vec<_>>(),
        [format!("refs/heads/{LOSSY}")]
    );
}

#[test]
fn ref_map_marks_a_checked_out_branch_that_is_not_utf8_as_head() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let mut repo = ctx.repo();
    pack_branches_not_utf8(&repo, &[b"refs/heads/caf\xe9"]);
    std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

    let labels = labels_named(&mut repo, LOSSY);

    assert!(labels[0].is_head);
}

#[test]
fn ref_map_tells_apart_two_branches_whose_names_differ_only_in_bytes_that_are_not_utf8() {
    let ctx = TestContext::builder()
        .with_file("README.md", "hello")
        .with_commit("Initial commit")
        .build();
    let mut repo = ctx.repo();
    pack_branches_not_utf8(&repo, &[b"refs/heads/caf\xe8", b"refs/heads/caf\xe9"]);
    std::fs::write(repo.path().join("HEAD"), b"ref: refs/heads/caf\xe9\n").unwrap();

    let labels = labels_named(&mut repo, LOSSY);

    assert_eq!(labels.iter().filter(|label| label.is_head).count(), 1);
}

#[test]
fn detects_unmerged_paths_in_a_conflicted_worktree() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .checkout("feature")
        .with_file("file.txt", "feature content")
        .with_commit("Feature commit")
        .checkout("main")
        .with_file("file.txt", "main content")
        .with_commit("Main commit")
        .with_conflict("feature")
        .build();

    assert!(has_unmerged_paths(&ctx.repo()).unwrap());
}

#[test]
fn reports_no_unmerged_paths_in_a_clean_worktree() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build();

    assert!(!has_unmerged_paths(&ctx.repo()).unwrap());
}

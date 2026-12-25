use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::RemoteCommit;
use trunk_review::reviewdb::Store;

use crate::common::context::TestContext;
use crate::review_follow::fixtures::comments::comment_on;

pub(crate) const BASE: &str = "one\ntwo\nthree\n";

pub(crate) const UPSTREAM: &str = "zero\none\ntwo\nthree\n";

pub(crate) const LOCAL: &str = "one\ntwo\nthree\nfour\n";

/// A clone one commit behind its remote, whose upstream inserted a line at the top
/// of `a.txt`, with a local commit adding a line at the bottom.
pub(crate) fn behind_upstream() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", BASE)
        .with_commit("base")
        .with_remote("origin")
        .with_pushed("origin", "main")
        .with_tracking("origin", "main")
        .with_remote_commit(RemoteCommit {
            remote: "origin".into(),
            branch: "main".into(),
            path: "a.txt".into(),
            content: UPSTREAM.into(),
            message: "upstream adds zero".into(),
        })
        .with_file("a.txt", LOCAL)
        .with_commit("local adds four")
        .build()
}

pub(crate) fn commit_at(ctx: &TestContext, rev: &str) -> CommitId {
    git(ctx, &["rev-parse", rev]).parse().unwrap()
}

pub(crate) fn git(ctx: &TestContext, args: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(args)
        .current_dir(ctx.repo_path())
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?} failed: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

/// Rewrites the local commit's own line, the way an agent's fixup squashed into
/// the commented commit does.
pub(crate) fn amend_line_four(ctx: &TestContext, text: &str) {
    std::fs::write(
        ctx.repo_path().join("a.txt"),
        format!("one\ntwo\nthree\n{text}\n"),
    )
    .unwrap();
    git(ctx, &["commit", "--quiet", "--amend", "--no-edit", "--all"]);
}

pub(crate) const SAME_SECOND: i64 = 1_800_000_000;

/// Two local commits authored in the same second, as an agent's quick
/// successive commits are, the second adding line four.
pub(crate) fn same_second_pair() -> TestContext {
    TestContext::builder()
        .with_file("a.txt", BASE)
        .with_commit("base")
        .with_file("b.txt", "sibling\n")
        .with_commit_at("sibling adds b", SAME_SECOND)
        .with_file("a.txt", LOCAL)
        .with_commit_at("local adds four", SAME_SECOND)
        .build()
}

/// Comments on the local commit and pulls with rebase in a terminal, returning
/// the commit that left the graph. The comment gives the next publication's
/// follow a thread to move, so the follow a test waits out has real work.
pub(crate) fn commented_then_pulled_with_rebase(ctx: &TestContext, store: &Store) -> CommitId {
    let written_on = commit_at(ctx, "HEAD");
    comment_on(store, ctx, written_on, 4);
    git(ctx, &["pull", "--rebase", "--quiet"]);

    written_on
}

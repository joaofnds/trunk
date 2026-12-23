use std::path::Path;

use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};

/// A file name long enough that `git pull` writes about 200 bytes to stdout for
/// the file, in its diffstat line and its `create mode` line together.
fn bulk_file(i: usize) -> String {
    format!("bulk-{i:05}-{}.txt", "x".repeat(90))
}

/// One commit adding `count` files, so the merge output `git pull` writes to
/// stdout runs about 200 bytes per file.
fn commit_many_on_remote(bare: &Path, branch: &str, count: usize, message: &str) {
    let repo = git2::Repository::open(bare).unwrap();
    let tip = repo
        .find_reference(&format!("refs/heads/{branch}"))
        .unwrap()
        .peel_to_commit()
        .unwrap();
    let mut builder = repo.treebuilder(Some(&tip.tree().unwrap())).unwrap();
    for i in 0..count {
        let blob = repo.blob(format!("line {i}\n").as_bytes()).unwrap();
        builder
            .insert(bulk_file(i), blob, git2::FileMode::Blob.into())
            .unwrap();
    }
    let tree = repo.find_tree(builder.write().unwrap()).unwrap();
    let sig =
        git2::Signature::new("Test User", "test@example.com", &git2::Time::new(0, 0)).unwrap();
    repo.commit(
        Some(&format!("refs/heads/{branch}")),
        &sig,
        &sig,
        message,
        &tree,
        &[&tip],
    )
    .unwrap();
}

// --- live remote operations ---

#[test]
fn clean_pull_returns_ok() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    commit_on_remote(
        &bare_remote(&ctx, "origin"),
        "main",
        "upstream.txt",
        "from the remote",
        "Remote commit",
    );

    remote.pull(None).unwrap();

    let summaries: Vec<String> = remote
        .cached_graph()
        .expect("pull refreshes the cached graph")
        .layout()
        .commits
        .iter()
        .map(|c| c.summary.clone())
        .collect();
    assert!(
        summaries.contains(&"Remote commit".to_string()),
        "pull should bring the remote commit into the graph; got {summaries:?}"
    );
}

#[test]
fn pull_completes_when_the_diffstat_outgrows_the_stdout_pipe_buffer() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    commit_many_on_remote(&bare_remote(&ctx, "origin"), "main", 1000, "Bulk import");

    remote.pull(None).unwrap();

    assert!(ctx.repo_path().join(bulk_file(999)).exists());
}

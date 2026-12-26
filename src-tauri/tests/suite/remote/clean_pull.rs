use std::path::Path;

use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{
    bare_remote, commit_files_on_remote, commit_on_remote, track_upstream,
};

/// A file name long enough that `git pull` writes about 200 bytes to stdout for
/// the file, in its diffstat line and its `create mode` line together.
fn bulk_file(i: usize) -> String {
    format!("bulk-{i:05}-{}.txt", "x".repeat(90))
}

fn commit_many_on_remote(bare: &Path, branch: &str, count: usize, message: &str) {
    let files: Vec<_> = (0..count)
        .map(|i| (bulk_file(i), format!("line {i}\n")))
        .collect();
    let files: Vec<_> = files
        .iter()
        .map(|(name, text)| (name.as_str(), Some(text.as_str())))
        .collect();

    commit_files_on_remote(bare, branch, &files, message);
}

#[test]
fn a_pull_brings_the_remotes_commit_into_the_graph() {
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

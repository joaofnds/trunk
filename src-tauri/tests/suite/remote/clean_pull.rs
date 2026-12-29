mod bulk_commits;

use crate::common::context::TestContext;
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};
use bulk_commits::{bulk_file, commit_many_on_remote};

#[test]
fn a_pull_brings_the_remotes_commit_into_the_graph() {
    let context = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    let remote = context.remote();
    remote.push().unwrap();
    commit_on_remote(
        &bare_remote(&context, "origin"),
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
    let context = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    let remote = context.remote();
    remote.push().unwrap();
    commit_many_on_remote(
        &bare_remote(&context, "origin"),
        "main",
        1000,
        "Bulk import",
    );

    remote.pull(None).unwrap();

    assert!(context.repo_path().join(bulk_file(999)).exists());
}

use trunk_git::error::Code;
use trunk_git::operation::mid_operation::has_unmerged_paths;
use trunk_lib::remote::PullStrategy;

use crate::common::context::TestContext;
use crate::remote::fixtures::divergence::diverged_on_file_txt;
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};
use crate::remote::fixtures::stops::{a_merge_stopped_at, a_rebase_stopped_at};

#[test]
fn pull_reports_autostash_conflict() {
    let context = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    context
        .repo()
        .config()
        .unwrap()
        .set_bool("rebase.autostash", true)
        .unwrap();
    let remote = context.remote();
    remote.push().unwrap();
    commit_on_remote(
        &bare_remote(&context, "origin"),
        "main",
        "file.txt",
        "remote content",
        "Remote commit",
    );
    context.write("file.txt", "local content");

    let error = remote.pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(error.code, Code::AutostashConflict);
    let summaries: Vec<String> = remote
        .cached_graph()
        .expect("the graph is refreshed before the conflict is reported")
        .layout()
        .commits
        .iter()
        .map(|c| c.summary.clone())
        .collect();
    assert!(
        summaries.contains(&"Remote commit".to_string()),
        "the cache must already hold the post-pull graph when the Err arrives; got {summaries:?}"
    );
}

#[test]
fn pull_over_a_preexisting_stash_pop_conflict_is_not_blamed_as_an_autostash_conflict() {
    let context = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&context, "origin", "main");
    let remote = context.remote();
    remote.push().unwrap();
    context.write("file.txt", "stashed content");
    context.stage_file("file.txt").unwrap();
    context.stash_save("wip").unwrap();
    context.write("file.txt", "committed content");
    context.stage_file("file.txt").unwrap();
    context.create_commit("Diverging commit", None).unwrap();
    context.stash_pop(context.top_stash_oid()).unwrap();
    assert!(
        has_unmerged_paths(&context.repo()).unwrap(),
        "setup precondition: the pop leaves conflicted paths behind"
    );

    let error = remote.pull(None).unwrap_err();

    assert_eq!(
        error.code,
        Code::RemoteError,
        "git refuses to pull at all over an unmerged index"
    );
    assert_ne!(
        error.code,
        Code::AutostashConflict,
        "a conflict the pull did not cause must never be reported as one it did"
    );
}

#[test]
fn merge_pull_that_conflicts_names_the_conflict() {
    let context = diverged_on_file_txt("false");
    context.set_config(&[("pull.rebase", "false")]);

    let pulled = context.remote().pull(None).unwrap();

    assert_eq!(pulled.outcome, a_merge_stopped_at(&context, "origin/main"));
}

#[test]
fn a_rebasing_pull_that_conflicts_is_named_when_git_gives_no_conflict_advice() {
    let context = diverged_on_file_txt("false");
    context.set_config(&[("advice.mergeConflict", "false")]);

    let pulled = context.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(pulled.outcome, a_rebase_stopped_at(&context, "main"));
}

#[test]
fn a_pull_refused_while_a_merge_is_stopped_on_a_conflict_is_no_new_conflict() {
    let context = diverged_on_file_txt("false");
    context.set_config(&[("pull.rebase", "false")]);
    context.remote().pull(None).unwrap();

    let error = context.remote().pull(None).unwrap_err();

    assert_eq!(error.code, Code::RemoteError);
}

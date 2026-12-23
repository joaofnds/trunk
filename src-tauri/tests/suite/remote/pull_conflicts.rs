use trunk_git::error::Code;
use trunk_git::mid_operation::has_unmerged_paths;
use trunk_lib::remote::PullStrategy;

use crate::common::context::TestContext;
use crate::remote::fixtures::divergence::diverged_on_file_txt;
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};
use crate::remote::fixtures::repo::set_config;

#[test]
fn pull_reports_autostash_conflict() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("rebase.autostash", true)
        .unwrap();
    let remote = ctx.remote();
    remote.push().unwrap();
    commit_on_remote(
        &bare_remote(&ctx, "origin"),
        "main",
        "file.txt",
        "remote content",
        "Remote commit",
    );
    std::fs::write(ctx.repo_path().join("file.txt"), "local content").unwrap();

    let err = remote.pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::AutostashConflict);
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
    let ctx = TestContext::builder()
        .with_file("file.txt", "base")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    let remote = ctx.remote();
    remote.push().unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "stashed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.stash_save("wip").unwrap();
    std::fs::write(ctx.repo_path().join("file.txt"), "committed content").unwrap();
    ctx.stage_file("file.txt").unwrap();
    ctx.create_commit("Diverging commit", None).unwrap();
    ctx.stash_pop(ctx.top_stash_oid()).unwrap_err();
    assert!(
        has_unmerged_paths(&ctx.repo()).unwrap(),
        "setup precondition: the pop leaves conflicted paths behind"
    );

    let err = remote.pull(None).unwrap_err();

    assert_eq!(
        err.code,
        Code::RemoteError,
        "git refuses to pull at all over an unmerged index"
    );
    assert_ne!(
        err.code,
        Code::AutostashConflict,
        "a conflict the pull did not cause must never be reported as one it did"
    );
}

#[test]
fn merge_pull_that_conflicts_names_the_conflict() {
    let ctx = diverged_on_file_txt("false");
    set_config(&ctx, &[("pull.rebase", "false")]);

    let err = ctx.remote().pull(None).unwrap_err();

    assert_eq!(err.code, Code::MergeConflict);
    assert!(
        err.message
            .contains("CONFLICT (content): Merge conflict in file.txt"),
        "{}",
        err.message
    );
}

#[test]
fn a_rebasing_pull_that_conflicts_is_named_when_git_gives_no_conflict_advice() {
    let ctx = diverged_on_file_txt("false");
    set_config(&ctx, &[("advice.mergeConflict", "false")]);

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RebaseConflict);
}

#[test]
fn a_pull_refused_while_a_merge_is_stopped_on_a_conflict_is_no_new_conflict() {
    let ctx = diverged_on_file_txt("false");
    set_config(&ctx, &[("pull.rebase", "false")]);
    ctx.remote().pull(None).unwrap_err();

    let err = ctx.remote().pull(None).unwrap_err();

    assert_eq!(err.code, Code::RemoteError);
}

use trunk_git::error::Code;
use trunk_git::test_repo::git;
use trunk_lib::remote::PullStrategy;

use crate::remote::fixtures::divergence::{pushed, upstream_changes_file_txt};
use crate::remote::fixtures::remote::{
    bare_remote, branch_on_remote, commit_on_remote, has_branch, remote_tip, track_upstream,
};
use crate::remote::fixtures::repo::{read, repo_on_main};

#[cfg(unix)]
#[test]
fn pull_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = pushed("false");
    upstream_changes_file_txt(&ctx);
    let left_running = ctx.install_hook_leaving_a_process_running("post-merge");

    let result = ctx.remote().pull(Some(PullStrategy::FfOnly));

    left_running.release();
    result.unwrap();
    assert_eq!(read(&ctx, "file.txt"), "remote content");
}

#[cfg(unix)]
#[test]
fn push_its_pre_push_hook_refuses_reports_the_hooks_reason_as_a_remote_error() {
    let ctx = repo_on_main();
    track_upstream(&ctx, "origin", "main");
    ctx.install_hook("pre-push", "echo 'run the tests first' >&2\nexit 1");

    let err = ctx.remote().push().unwrap_err();

    assert_eq!(err.code, Code::RemoteError);
    assert!(
        err.message.contains("run the tests first"),
        "{}",
        err.message
    );
}

#[cfg(unix)]
#[test]
fn push_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = repo_on_main();
    track_upstream(&ctx, "origin", "main");
    let left_running = ctx.install_hook_leaving_a_process_running("pre-push");

    let result = ctx.remote().push();

    left_running.release();
    result.unwrap();
    assert_eq!(
        remote_tip(&bare_remote(&ctx, "origin"), "main").to_string(),
        ctx.resolve_ref("main").unwrap()
    );
}

#[cfg(unix)]
#[test]
fn fetch_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    git(ctx.repo_path(), &["push", "origin", "main"]);
    commit_on_remote(&bare, "main", "theirs.txt", "theirs", "Their commit");
    let left_running = ctx.install_hook_leaving_a_process_running("reference-transaction");

    let result = ctx.remote().fetch();

    left_running.release();
    result.unwrap();
    assert_eq!(
        ctx.resolve_ref("origin/main").unwrap(),
        remote_tip(&bare, "main").to_string()
    );
}

#[cfg(unix)]
#[test]
fn delete_remote_branch_returns_while_a_process_its_hook_started_still_runs() {
    let ctx = repo_on_main();
    let bare = bare_remote(&ctx, "origin");
    branch_on_remote(&ctx, "feature");
    let left_running = ctx.install_hook_leaving_a_process_running("pre-push");

    let result = ctx.remote().delete_remote_branch("origin/feature");

    left_running.release();
    result.unwrap();
    assert!(!has_branch(&bare, "feature"));
}

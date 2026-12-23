use trunk_git::error::Code;
use trunk_lib::remote::PullStrategy;

use crate::common::context::TestContext;
use crate::remote::fixtures::divergence::{pushed, upstream_changes_file_txt};
use crate::remote::fixtures::remote::{bare_remote, commit_on_remote, track_upstream};
use crate::remote::fixtures::repo::{read, set_config, write};
use crate::remote::fixtures::safety_copy::stash_names;

/// A local commit on `notes.txt` and an upstream commit on `file.txt`, so the branch
/// and its upstream have diverged and either way of combining them succeeds.
fn diverged_apart() -> TestContext {
    let ctx = pushed("false");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "notes.txt", "local notes");
    ctx.stage_file("notes.txt").unwrap();
    ctx.create_commit("Local commit", None).unwrap();
    ctx
}

/// `file.txt` pushed with no autostash configured, an upstream commit that changes its
/// first line, and an uncommitted change to its last, so git refuses the pull unless it
/// stashes the change around it.
fn dirty_where_upstream_changed_another_line() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("file.txt", "one\ntwo\nthree\n")
        .with_commit("Initial commit")
        .with_remote("origin")
        .build();
    track_upstream(&ctx, "origin", "main");
    ctx.remote().push().unwrap();
    commit_on_remote(
        &bare_remote(&ctx, "origin"),
        "main",
        "file.txt",
        "ONE\ntwo\nthree\n",
        "Remote commit",
    );
    write(&ctx, "file.txt", "one\ntwo\nTHREE\n");
    ctx
}

const CARRIED: &str = "ONE\ntwo\nTHREE\n";

/// Pulls over an uncommitted change with `config` set, and returns the file the pull
/// left, or why it refused.
fn file_after_pull(
    config: &[(&str, &str)],
    strategy: Option<PullStrategy>,
) -> Result<String, String> {
    let ctx = dirty_where_upstream_changed_another_line();
    set_config(&ctx, config);

    ctx.remote()
        .pull(strategy)
        .map_err(|error| format!("{}: {}", error.code, error.message))?;

    Ok(read(&ctx, "file.txt"))
}

/// Pulls over an uncommitted change where `config` forbids stashing it, and returns
/// the refusal's code with the file the refusal left.
fn refused_pull(config: &[(&str, &str)], strategy: Option<PullStrategy>) -> (Code, String) {
    let ctx = dirty_where_upstream_changed_another_line();
    set_config(&ctx, config);

    let refusal = ctx.remote().pull(strategy).unwrap_err();

    (refusal.code, read(&ctx, "file.txt"))
}

fn head_parents(ctx: &TestContext) -> Vec<String> {
    let repo = ctx.repo();
    let head = repo.head().unwrap().peel_to_commit().unwrap();
    head.parents()
        .map(|parent| parent.summary().unwrap().unwrap_or("").to_string())
        .collect()
}

#[test]
fn pull_carries_an_uncommitted_change_across_a_merge() {
    let ctx = dirty_where_upstream_changed_another_line();

    ctx.remote().pull(None).unwrap();

    assert_eq!(read(&ctx, "file.txt"), "ONE\ntwo\nTHREE\n");
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
}

#[test]
fn pull_carries_an_uncommitted_change_across_a_rebase() {
    let ctx = dirty_where_upstream_changed_another_line();

    ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(read(&ctx, "file.txt"), "ONE\ntwo\nTHREE\n");
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
}

#[test]
fn rebase_pull_carries_an_uncommitted_change_when_only_merges_autostash() {
    assert_eq!(
        file_after_pull(&[("merge.autostash", "true")], Some(PullStrategy::Rebase)),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn merge_pull_carries_an_uncommitted_change_when_only_rebases_autostash() {
    assert_eq!(
        file_after_pull(&[("rebase.autostash", "true")], None),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn pull_the_repository_rebases_carries_an_uncommitted_change_when_only_merges_autostash() {
    assert_eq!(
        file_after_pull(
            &[("pull.rebase", "true"), ("merge.autostash", "true")],
            Some(PullStrategy::Ff)
        ),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn pull_the_branch_rebases_carries_an_uncommitted_change_when_only_merges_autostash() {
    assert_eq!(
        file_after_pull(
            &[
                ("branch.main.rebase", "merges"),
                ("merge.autostash", "true")
            ],
            Some(PullStrategy::FfOnly)
        ),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn pull_the_branch_merges_carries_an_uncommitted_change_when_only_rebases_autostash() {
    assert_eq!(
        file_after_pull(
            &[
                ("pull.rebase", "true"),
                ("branch.main.rebase", "false"),
                ("rebase.autostash", "true"),
            ],
            None
        ),
        Ok(CARRIED.to_owned())
    );
}

#[test]
fn merge_pull_leaves_an_uncommitted_change_where_merges_must_not_autostash() {
    assert_eq!(
        refused_pull(&[("merge.autostash", "false")], None),
        (Code::RemoteError, "one\ntwo\nTHREE\n".to_owned())
    );
}

#[test]
fn rebase_pull_leaves_an_uncommitted_change_where_rebases_must_not_autostash() {
    assert_eq!(
        refused_pull(&[("rebase.autostash", "false")], Some(PullStrategy::Rebase)),
        (Code::RemoteError, "one\ntwo\nTHREE\n".to_owned())
    );
}

#[test]
fn pull_merges_a_branch_that_diverged_from_its_upstream() {
    let ctx = diverged_apart();

    ctx.remote().pull(None).unwrap();

    assert_eq!(head_parents(&ctx), ["Local commit", "Remote commit"]);
}

#[test]
fn pull_rebases_when_the_repository_asks_pulls_to_rebase() {
    let ctx = diverged_apart();
    set_config(&ctx, &[("pull.rebase", "true")]);

    ctx.remote().pull(None).unwrap();

    assert_eq!(head_parents(&ctx), ["Remote commit"]);
}

#[test]
fn pull_refuses_to_merge_when_the_repository_allows_only_fast_forwards() {
    let ctx = diverged_apart();
    set_config(&ctx, &[("pull.ff", "only")]);

    ctx.remote().pull(None).unwrap_err();

    assert_eq!(head_parents(&ctx), ["Initial commit"]);
}

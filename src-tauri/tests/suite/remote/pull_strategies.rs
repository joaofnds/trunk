mod diverged_repositories;
mod pulls;

use trunk_git::error::Code;
use trunk_lib::remote::PullStrategy;

use crate::remote::fixtures::repo::read;
use crate::remote::fixtures::safety_copy::stash_names;
use diverged_repositories::{dirty_where_upstream_changed_another_line, diverged_apart};
use pulls::{file_after_pull, head_parents, refused_pull};

const CARRIED: &str = "ONE\ntwo\nTHREE\n";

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
    ctx.set_config(&[("pull.rebase", "true")]);

    ctx.remote().pull(None).unwrap();

    assert_eq!(head_parents(&ctx), ["Remote commit"]);
}

#[test]
fn pull_refuses_to_merge_when_the_repository_allows_only_fast_forwards() {
    let ctx = diverged_apart();
    ctx.set_config(&[("pull.ff", "only")]);

    ctx.remote().pull(None).unwrap_err();

    assert_eq!(head_parents(&ctx), ["Initial commit"]);
}

#[test]
fn a_pull_that_may_only_fast_forward_and_cannot_says_so() {
    let ctx = diverged_apart();

    let err = ctx.remote().pull(Some(PullStrategy::FfOnly)).unwrap_err();

    assert_eq!(err.code, Code::NotFastForward);
}

#[test]
fn pull_refuses_to_merge_past_fast_forwards_only_where_the_working_tree_is_elsewhere() {
    let ctx = diverged_apart();
    ctx.set_config(&[("pull.ff", "only")]);
    ctx.move_working_tree_out(&["file.txt", "notes.txt"]);

    ctx.remote().pull(None).unwrap_err();

    assert_eq!(head_parents(&ctx), ["Initial commit"]);
}

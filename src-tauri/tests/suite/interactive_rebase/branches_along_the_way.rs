//! What `rebase.updateRefs` asks of a rebase: that each branch in the range moves with it.

use trunk_lib::operation::interactive_rebase::RebaseAction;

use crate::common::context::TestContext;
use crate::interactive_rebase::fixtures::history::four_commit_ctx;
use crate::interactive_rebase::fixtures::reading::{oid_of, oids_oldest_first};
use crate::interactive_rebase::fixtures::todo_rows::todo;

/// Four commits with `along` on the third, in a repository where git writes its todo as
/// `settings` say.
fn with_a_branch_on_the_third(settings: &[&str]) -> (TestContext, Vec<git2::Oid>) {
    let (ctx, oids) = four_commit_ctx();
    move_branches_along(&ctx, oids[2], settings);

    (ctx, oids)
}

fn move_branches_along(ctx: &TestContext, along: git2::Oid, settings: &[&str]) {
    let repo = ctx.repo();
    let commit = repo.find_commit(along).unwrap();
    repo.branch("along", &commit, false).unwrap();

    let mut config = repo.config().unwrap();
    config.set_bool("commit.gpgsign", false).unwrap();
    config.set_bool("rebase.updateRefs", true).unwrap();
    for setting in settings {
        config.set_bool(setting, true).unwrap();
    }
}

fn commit_of_the_branch(ctx: &TestContext) -> git2::Oid {
    ctx.repo().refname_to_id("refs/heads/along").unwrap()
}

#[test]
fn a_branch_moves_with_its_commit() {
    let (ctx, oids) = with_a_branch_on_the_third(&[]);

    ctx.start_interactive_rebase(
        Some(oids[0].into()),
        &[
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[1], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Pick, None),
        ],
    )
    .unwrap();

    assert_eq!(commit_of_the_branch(&ctx), oid_of(&ctx, "C3"));
}

#[test]
fn a_branch_moves_where_git_shortens_its_commands() {
    let (ctx, oids) = with_a_branch_on_the_third(&["rebase.abbreviateCommands"]);

    ctx.start_interactive_rebase(
        Some(oids[0].into()),
        &[
            todo(oids[1], RebaseAction::Reword, Some("Rewritten")),
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Pick, None),
        ],
    )
    .unwrap();

    assert_eq!(commit_of_the_branch(&ctx), oid_of(&ctx, "C3"));
}

#[test]
fn a_branch_whose_commit_is_dropped_moves_to_the_one_before() {
    let (ctx, oids) = with_a_branch_on_the_third(&[]);

    ctx.start_interactive_rebase(
        Some(oids[0].into()),
        &[
            todo(oids[1], RebaseAction::Reword, Some("Rewritten")),
            todo(oids[2], RebaseAction::Drop, None),
            todo(oids[3], RebaseAction::Pick, None),
        ],
    )
    .unwrap();

    assert_eq!(commit_of_the_branch(&ctx), oid_of(&ctx, "Rewritten"));
}

#[test]
fn a_branch_stays_with_its_commit_where_git_would_move_a_fixup_beside_it() {
    let ctx = TestContext::builder()
        .with_file("base.txt", "base")
        .with_commit("Base")
        .with_file("target.txt", "target")
        .with_commit("Target")
        .with_file("next.txt", "next")
        .with_commit("Next")
        .with_file("fixup.txt", "fixup")
        .with_commit("fixup! Target")
        .build();
    let oids = oids_oldest_first(&ctx);
    move_branches_along(&ctx, oids[1], &["rebase.autoSquash"]);

    ctx.start_interactive_rebase(
        Some(oids[0].into()),
        &[
            todo(oids[1], RebaseAction::Reword, Some("Rewritten")),
            todo(oids[2], RebaseAction::Pick, None),
            todo(oids[3], RebaseAction::Pick, None),
        ],
    )
    .unwrap();

    assert_eq!(commit_of_the_branch(&ctx), oid_of(&ctx, "Rewritten"));
}

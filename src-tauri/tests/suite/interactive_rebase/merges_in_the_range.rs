use trunk_git::error::Code;
use trunk_lib::operation::interactive_rebase::RebaseAction;
use trunk_lib::operation::interactive_rebase::RebaseStartResult;

use crate::common::context::TestContext;
use crate::interactive_rebase::fixtures::history::without_commit_signing;
use crate::interactive_rebase::fixtures::reading::assert_nothing_moved;
use crate::interactive_rebase::fixtures::reading::full_message_of_head;
use crate::interactive_rebase::fixtures::reading::head_of_main;
use crate::interactive_rebase::fixtures::reading::oid_of;
use crate::interactive_rebase::fixtures::todo_rows::todo;

/// A, B, then a side commit S merged back as M, then C on top.
fn merge_in_range_ctx() -> TestContext {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit("A")
        .with_file("b.txt", "b")
        .with_commit("B")
        .with_branch("side")
        .checkout("side")
        .with_file("s.txt", "s")
        .with_commit("S")
        .checkout("main")
        .merge("side")
        .with_file("c.txt", "c")
        .with_commit("C")
        .build();
    without_commit_signing(&ctx);
    ctx
}

fn short(oid: git2::Oid) -> String {
    oid.to_string()[..7].to_string()
}

#[test]
fn a_todo_over_a_range_holding_a_merge_is_refused_naming_the_merge() {
    let ctx = merge_in_range_ctx();
    let merge = oid_of(&ctx, "Merge branch 'side'");

    let err = ctx
        .get_rebase_todo(&oid_of(&ctx, "A").to_string(), false)
        .expect_err("a range holding a merge must not list");

    assert_eq!(err.code, Code::RebaseHasMerge);
    assert_eq!(
        err.message,
        format!(
            "Interactive rebase can't replay merge commits. {} Merge branch 'side' is a merge in this range.",
            short(merge)
        )
    );
}

#[test]
fn a_merge_below_the_base_lists_and_replays_the_commits_above_it() {
    let ctx = merge_in_range_ctx();
    let merge = oid_of(&ctx, "Merge branch 'side'");

    let listing = ctx.get_rebase_todo(&merge.to_string(), false).unwrap();
    let listed: Vec<&str> = listing
        .items
        .iter()
        .map(|item| item.summary.as_str())
        .collect();
    assert_eq!(listed, ["C"]);

    let outcome = ctx
        .start_interactive_rebase(
            listing.base_oid.as_deref(),
            &[todo(
                oid_of(&ctx, "C"),
                RebaseAction::Reword,
                Some("C reworded"),
            )],
        )
        .unwrap();

    assert_eq!(outcome, RebaseStartResult::Completed);
    assert_eq!(full_message_of_head(&ctx).trim_end(), "C reworded");
    assert_eq!(
        ctx.repo()
            .head()
            .unwrap()
            .peel_to_commit()
            .unwrap()
            .parent_id(0)
            .unwrap(),
        merge,
        "the merge below the base stays as it was"
    );
}

#[test]
fn a_todo_over_several_merges_names_the_oldest_and_counts_the_rest() {
    let ctx = TestContext::builder()
        .with_file("a.txt", "a")
        .with_commit("A")
        .with_file("b.txt", "b")
        .with_commit("B")
        .with_branch("side1")
        .checkout("side1")
        .with_file("s1.txt", "s1")
        .with_commit("S1")
        .checkout("main")
        .merge("side1")
        .with_branch("side2")
        .checkout("side2")
        .with_file("s2.txt", "s2")
        .with_commit("S2")
        .checkout("main")
        .merge("side2")
        .with_file("c.txt", "c")
        .with_commit("C")
        .build();
    let oldest_merge = oid_of(&ctx, "Merge branch 'side1'");

    let err = ctx
        .get_rebase_todo(&oid_of(&ctx, "A").to_string(), false)
        .expect_err("a range holding merges must not list");

    assert_eq!(
        err.message,
        format!(
            "Interactive rebase can't replay merge commits. {} Merge branch 'side1' is a merge in this range, and 1 more.",
            short(oldest_merge)
        )
    );
}

#[test]
fn an_inclusive_todo_from_the_merge_itself_is_refused() {
    let ctx = merge_in_range_ctx();
    let merge = oid_of(&ctx, "Merge branch 'side'");

    let err = ctx
        .get_rebase_todo(&merge.to_string(), true)
        .expect_err("the clicked merge is in its own range");

    assert_eq!(err.code, Code::RebaseHasMerge);
    assert!(
        err.message.contains(&short(merge)),
        "the refusal names the merge, got {:?}",
        err.message
    );
}

#[test]
fn a_start_over_a_range_holding_a_merge_is_refused_before_git_runs() {
    let ctx = merge_in_range_ctx();
    let head_before = head_of_main(&ctx);

    let err = ctx
        .start_interactive_rebase(
            Some(&oid_of(&ctx, "A").to_string()),
            &[
                todo(oid_of(&ctx, "B"), RebaseAction::Pick, None),
                todo(oid_of(&ctx, "S"), RebaseAction::Pick, None),
                todo(oid_of(&ctx, "C"), RebaseAction::Pick, None),
            ],
        )
        .expect_err("a todo that leaves the merge out must not flatten the branch");

    assert_eq!(err.code, Code::RebaseHasMerge);
    assert_nothing_moved(&ctx, head_before);
}

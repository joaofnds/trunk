use trunk_git::test_repo::unstage_everything;

use crate::common::context::TestContext;

fn main_and_feat() -> TestContext {
    TestContext::builder()
        .with_file("README.md", "base")
        .with_commit("Initial commit")
        .with_branch("feat")
        .checkout("feat")
        .with_file("README.md", "feature side")
        .with_commit("Feature edit")
        .checkout("main")
        .build()
}

#[test]
fn checkout_branch_keeps_the_other_writers_file() {
    let ctx = main_and_feat();

    ctx.act_while_another_writer_stages("a.txt", || ctx.checkout_branch("feat"))
        .expect("checkout_branch failed");

    assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
}

#[test]
fn fast_forward_to_leaves_only_the_other_writers_file_staged() {
    let ctx = main_and_feat();
    let feat = ctx.resolve_ref("feat").unwrap();

    ctx.act_while_another_writer_stages("a.txt", || ctx.fast_forward_to(&feat))
        .expect("fast_forward_to failed");

    assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
}

#[test]
fn checkout_branch_moves_head_before_the_next_writer_reads_it() {
    let ctx = main_and_feat();

    ctx.act_then_another_writer_at_release(
        |repo| unstage_everything(repo),
        || ctx.checkout_branch("feat"),
    )
    .expect("checkout_branch failed");

    assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
}

#[test]
fn checkout_remote_branch_moves_head_before_the_next_writer_reads_it() {
    let ctx = super::checking_out_a_remote_branch::repo_with_remote_topic("origin");

    ctx.act_then_another_writer_at_release(
        |repo| unstage_everything(repo),
        || {
            ctx.checkout_remote_branch("refs/remotes/origin/topic")
                .map(drop)
        },
    )
    .expect("checkout_remote_branch failed");

    assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
}

use crate::commit_actions::fixtures::history::build_two_commit_ctx;
use crate::common::drivers::staging::unstage_everything;

#[test]
fn carries_the_file_the_other_writer_staged_first() {
    let (mut ctx, first_oid, _second_oid) = build_two_commit_ctx();

    ctx.act_while_another_writer_stages("a.txt", |ctx| ctx.checkout_commit(&first_oid).map(drop))
        .expect("checkout_commit failed");

    assert_eq!(
        ctx.repo().head().unwrap().target().unwrap().to_string(),
        first_oid
    );
    assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
}

#[test]
fn moves_head_before_the_next_writer_reads_it() {
    let (mut ctx, first_oid, _second_oid) = build_two_commit_ctx();

    ctx.act_then_another_writer_at_release(
        |repo| unstage_everything(repo),
        |ctx| ctx.checkout_commit(&first_oid).map(drop),
    )
    .expect("checkout_commit failed");

    assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
}

use trunk_git::error::Code;

use crate::common::context::TestContext;
use crate::operation_state::fixtures::diverged::diverged_on_one_file;

fn rebase_stopped_on_a_conflict() -> TestContext {
    let ctx = diverged_on_one_file();
    ctx.rebase_branch("main").expect("rebase_branch failed");
    assert!(
        has_conflicts(&ctx),
        "the rebase did not stop on its conflict"
    );

    ctx
}

fn resolve(ctx: &TestContext) {
    std::fs::write(ctx.repo_path().join("file.txt"), "resolved content\n").unwrap();
    ctx.mark_resolved("file.txt").unwrap();
}

fn has_conflicts(ctx: &TestContext) -> bool {
    ctx.repo().index().unwrap().has_conflicts()
}

#[test]
fn rebase_continue_commits_its_message_and_the_file_the_other_writer_staged_first() {
    let ctx = rebase_stopped_on_a_conflict();
    resolve(&ctx);

    ctx.act_while_another_writer_stages("a.txt", || {
        ctx.rebase_continue(Some("Resolved feature")).map(drop)
    })
    .expect("rebase_continue failed");

    ctx.assert_head_message("Resolved feature");
    ctx.assert_head_has_file("a.txt");
    assert_eq!(ctx.paths_staged_over_head(), Vec::<String>::new());
}

#[test]
fn rebase_skip_leaves_no_conflict_behind() {
    let ctx = rebase_stopped_on_a_conflict();

    ctx.act_while_another_writer_stages("a.txt", || ctx.rebase_skip().map(drop))
        .expect("rebase_skip failed");

    assert!(!has_conflicts(&ctx));
}

#[test]
fn rebase_abort_leaves_no_conflict_behind() {
    let ctx = rebase_stopped_on_a_conflict();

    ctx.act_while_another_writer_stages("a.txt", || ctx.rebase_abort().map(drop))
        .expect("rebase_abort failed");

    assert!(!has_conflicts(&ctx));
}

#[test]
fn rebase_branch_refuses_once_the_other_writer_staged_a_file() {
    let ctx = diverged_on_one_file();
    ctx.repo()
        .config()
        .unwrap()
        .set_bool("rebase.autoStash", false)
        .unwrap();
    let feature_before = ctx.resolve_ref("feature").unwrap();

    let err = ctx
        .act_while_another_writer_stages("a.txt", || ctx.rebase_branch("main").map(drop))
        .expect_err("rebase_branch ran over a staged file");

    assert_eq!(err.code, Code::RebaseError);
    assert_eq!(ctx.resolve_ref("feature").unwrap(), feature_before);
    assert_eq!(ctx.paths_staged_over_head(), ["a.txt"]);
}

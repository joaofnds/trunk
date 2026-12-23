use trunk_git::error::Code;

use crate::branches::fixtures::branches::{branch_with_two_commits_of_its_own, force_branch};

#[test]
fn redoing_a_delete_deletes_the_restored_branch_again() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.restore_branch(&deleted).unwrap();

    let again = ctx
        .redo_branch_delete("feature", &deleted.tip.to_string())
        .unwrap();

    ctx.assert_branch_not_exists("feature");
    assert_eq!(again.tip, deleted.tip);
}

#[test]
fn redo_keeps_a_branch_that_moved_since_the_undo() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.restore_branch(&deleted).unwrap();
    let main = ctx.resolve_ref("main").unwrap();
    force_branch(&ctx, "feature", &main);

    let error = ctx
        .redo_branch_delete("feature", &deleted.tip.to_string())
        .unwrap_err();

    assert_eq!(error.code, Code::RedoStale);
    assert_eq!(ctx.resolve_ref("feature").unwrap(), main);
}

#[test]
fn redo_keeps_a_restored_branch_the_user_has_since_checked_out() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();
    ctx.restore_branch(&deleted).unwrap();
    ctx.checkout_branch("feature").unwrap();

    let error = ctx
        .redo_branch_delete("feature", &deleted.tip.to_string())
        .unwrap_err();

    assert_eq!(error.code, Code::CannotDeleteHead);
    assert_eq!(ctx.resolve_ref("feature").unwrap(), deleted.tip.to_string());
}

#[test]
fn redo_reports_a_branch_that_is_already_gone() {
    let ctx = branch_with_two_commits_of_its_own();
    let deleted = ctx.delete_branch("feature").unwrap();

    let error = ctx
        .redo_branch_delete("feature", &deleted.tip.to_string())
        .unwrap_err();

    assert_eq!(error.code, Code::RedoMissing);
}

use trunk_lib::operation::merge::MergeBeginResult;

use crate::common::context::TestContext;
use crate::operation_state::fixtures::diverged::diverged_on_one_file;

/// git parses options before positionals, so an argument reaching an option slot
/// is read as an option and never as the ref the user picked. `git rebase` turns
/// that into arbitrary code execution through `--exec`, and `git merge` into a
/// silent switch of merge target. A repo-controlled ref name reaches both.
fn plant_ref(ctx: &TestContext, name: &str, target: &str) {
    let repo = ctx.repo();
    let oid = repo.revparse_single(target).unwrap().id();
    repo.reference(name, oid, true, "plant").unwrap();
}

#[test]
fn merge_resolves_an_option_shaped_branch_name_as_a_ref() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .build();
    plant_ref(&ctx, "refs/heads/--no-ff", "HEAD");

    let result = ctx.merge_branch_begin("--no-ff");

    assert!(
        matches!(result, Ok(MergeBeginResult::FastForwarded)),
        "the branch named --no-ff should merge as a ref, not be parsed as an option: {:?}",
        result.err()
    );
}

#[test]
fn rebase_resolves_an_option_shaped_branch_name_as_a_ref() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "hello")
        .with_commit("Initial commit")
        .with_branch("feature")
        .with_file("main.txt", "main")
        .with_commit("Main commit")
        .build();
    plant_ref(&ctx, "refs/heads/--exec=/bin/false", "feature");

    let result = ctx.rebase_branch("--exec=/bin/false");

    assert!(
        result.is_ok(),
        "the branch named --exec=... should rebase as a ref, not run as a command: {:?}",
        result.err()
    );
}

#[test]
fn a_paused_rebase_names_the_branch_it_rebases_onto() {
    let ctx = diverged_on_one_file();

    let _ = ctx.rebase_branch("main");
    let info = ctx.get_operation_state();

    assert_eq!(info.source_branch.as_deref(), Some("feature"));
    assert_eq!(info.target_branch.as_deref(), Some("main"));
}

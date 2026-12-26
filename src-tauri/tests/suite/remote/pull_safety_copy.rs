use std::path::Path;

use trunk_git::copy_after_pull::CopyAfterPull;
use trunk_git::error::Code;
use trunk_git::operation::conflict_stop::Outcome;
use trunk_git::pull_safety::PullSafetyCopy;
use trunk_git::test_repo::git;
#[cfg(unix)]
use trunk_git::test_repo::write_program;
use trunk_lib::remote::PullStrategy;

use crate::common::context::TestContext;
use crate::remote::fixtures::divergence::{
    diverged_on_file_txt, pushed, upstream_changes_file_txt,
};
use crate::remote::fixtures::repo::{read, write};
use crate::remote::fixtures::safety_copy::{
    blob_at, pull_safety_copy_tree, stash_names, the_kept_copy,
};
use crate::remote::fixtures::script_barrier::shell_quote;
use crate::remote::fixtures::stops::{a_merge_stopped_at, a_rebase_stopped_at};

fn lock_the_stash_list(ctx: &TestContext) {
    std::fs::write(ctx.repo_path().join(".git/refs/stash.lock"), "").unwrap();
}

#[test]
fn pull_stopped_on_a_rebase_conflict_keeps_a_pull_safety_copy_of_the_uncommitted_change() {
    let ctx = diverged_on_file_txt("true");
    write(&ctx, "notes.txt", "uncommitted notes");

    let pulled = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(pulled.outcome, a_rebase_stopped_at(&ctx, "main"));
    assert_eq!(pulled.safety_copy, Some(the_kept_copy()));
    let copy = pull_safety_copy_tree(&ctx).expect("the pull leaves a pull safety copy");
    assert_eq!(blob_at(&ctx, copy, "notes.txt"), "uncommitted notes");
}

#[test]
fn saving_a_pull_safety_copy_leaves_the_index_and_the_working_tree_as_they_were() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base\n")
        .with_commit("Initial commit")
        .build();
    write(&ctx, "file.txt", "staged\n");
    ctx.stage_file("file.txt").unwrap();
    write(&ctx, "file.txt", "staged\nunstaged\n");
    let staged_blob = |repo: &git2::Repository| {
        repo.index()
            .unwrap()
            .get_path(Path::new("file.txt"), 0)
            .unwrap()
            .id
    };
    let index_before = staged_blob(&ctx.repo());

    let copy = PullSafetyCopy::save(&mut ctx.repo()).unwrap();

    assert!(copy.is_some(), "a dirty tree gets a copy");
    assert_eq!(staged_blob(&ctx.repo()), index_before);
    assert_eq!(read(&ctx, "file.txt"), "staged\nunstaged\n");
}

#[test]
fn a_pull_safety_copy_holds_the_working_tree_as_it_was() {
    let ctx = TestContext::builder()
        .with_file("file.txt", "base\n")
        .with_commit("Initial commit")
        .build();
    write(&ctx, "file.txt", "staged\n");
    ctx.stage_file("file.txt").unwrap();
    write(&ctx, "file.txt", "staged\nunstaged\n");

    PullSafetyCopy::save(&mut ctx.repo()).unwrap();

    let tree = pull_safety_copy_tree(&ctx).unwrap();
    assert_eq!(blob_at(&ctx, tree, "file.txt"), "staged\nunstaged\n");
}

#[test]
fn pull_that_finishes_clean_leaves_the_stash_list_as_it_was() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "notes.txt", "uncommitted notes");

    ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(stash_names(&ctx), Vec::<String>::new());
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

#[test]
fn pull_that_finishes_without_its_safety_copy_says_why_none_was_saved() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "notes.txt", "uncommitted notes");
    lock_the_stash_list(&ctx);

    let pulled = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(pulled.outcome, Outcome::Landed);
    let Some(CopyAfterPull::NotSaved { why }) = pulled.safety_copy else {
        panic!("no copy was saved, got {:?}", pulled.safety_copy);
    };

    assert!(why.contains("stash"), "{why}");
    assert_eq!(read(&ctx, "file.txt"), "remote content");
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

#[test]
fn pull_that_stops_on_a_conflict_without_its_safety_copy_says_so_beside_the_conflict() {
    let ctx = diverged_on_file_txt("true");
    write(&ctx, "notes.txt", "uncommitted notes");
    lock_the_stash_list(&ctx);

    let pulled = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(pulled.outcome, a_rebase_stopped_at(&ctx, "main"));
    assert!(matches!(
        pulled.safety_copy,
        Some(CopyAfterPull::NotSaved { .. })
    ));
}

#[test]
fn pull_with_nothing_uncommitted_needs_no_safety_copy() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    lock_the_stash_list(&ctx);

    let pulled = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(pulled.outcome, Outcome::Landed);
    assert_eq!(pulled.safety_copy, None);
}

#[test]
fn pull_that_git_refuses_on_a_dirty_tree_leaves_the_stash_list_and_the_tree_as_they_were() {
    let ctx = diverged_on_file_txt("false");
    write(&ctx, "notes.txt", "uncommitted notes");

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RemoteError);
    assert_eq!(err.pull_safety_copy, None);
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

#[test]
fn pull_on_a_clean_tree_makes_no_stash_entry() {
    let ctx = diverged_on_file_txt("true");

    let pulled = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(pulled.outcome, a_rebase_stopped_at(&ctx, "main"));
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
}

#[test]
fn pull_whose_autostash_reapply_conflicts_keeps_the_copy_beside_gits_own_entry() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "file.txt", "local content");

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::AutostashConflict);
    assert_eq!(err.pull_safety_copy, Some(the_kept_copy()));
    assert_eq!(stash_names(&ctx).len(), 2, "git's entry and the copy");
    let copy = pull_safety_copy_tree(&ctx).unwrap();
    assert_eq!(blob_at(&ctx, copy, "file.txt"), "local content");
}

#[test]
fn pull_that_git_finishes_with_a_merge_left_in_progress_names_the_copy() {
    let ctx = diverged_on_file_txt("false");
    ctx.set_config(&[
        ("pull.rebase", "false"),
        ("branch.main.mergeOptions", "--no-commit"),
    ]);
    ctx.stage_file("file.txt").unwrap();
    git(ctx.repo_path(), &["reset", "-q", "--hard", "HEAD~1"]);
    write(&ctx, "notes.txt", "uncommitted notes");
    git(
        ctx.repo_path(),
        &["commit", "-q", "--allow-empty", "-m", "Local commit"],
    );

    let pulled = ctx.remote().pull(None).unwrap();

    assert!(ctx.repo_path().join(".git/MERGE_HEAD").exists());
    assert_eq!(pulled.outcome, Outcome::Landed);
    assert_eq!(pulled.safety_copy, Some(the_kept_copy()));
}

#[test]
fn pull_over_a_resolved_merge_that_git_refuses_leaves_the_stash_list_as_it_was() {
    let ctx = diverged_on_file_txt("false");
    git(ctx.repo_path(), &["branch", "side", "HEAD~1"]);
    git(ctx.repo_path(), &["checkout", "-q", "side"]);
    write(&ctx, "side.txt", "side");
    git(ctx.repo_path(), &["add", "side.txt"]);
    git(ctx.repo_path(), &["commit", "-q", "-m", "Side commit"]);
    git(ctx.repo_path(), &["checkout", "-q", "main"]);
    git(
        ctx.repo_path(),
        &["merge", "--no-commit", "--no-ff", "side"],
    );
    assert!(ctx.repo_path().join(".git/MERGE_HEAD").exists());
    assert!(
        PullSafetyCopy::save(&mut ctx.repo()).unwrap().is_some(),
        "setup precondition: the staged merge is a tree the pull takes a copy of"
    );
    let dropped = ctx.top_stash_oid();
    ctx.stash_drop(dropped).unwrap();

    let err = ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap_err();

    assert_eq!(err.code, Code::RemoteError);
    assert_eq!(err.pull_safety_copy, None);
    assert_eq!(stash_names(&ctx), Vec::<String>::new());
}

#[test]
fn merge_pull_that_conflicts_with_merge_autostash_keeps_the_copy() {
    let ctx = diverged_on_file_txt("false");
    ctx.set_config(&[("pull.rebase", "false"), ("merge.autostash", "true")]);
    write(&ctx, "notes.txt", "uncommitted notes");

    let pulled = ctx.remote().pull(None).unwrap();

    assert_eq!(pulled.outcome, a_merge_stopped_at(&ctx, "origin/main"));
    assert!(ctx.repo_path().join(".git/MERGE_AUTOSTASH").exists());
    assert_eq!(pulled.safety_copy, Some(the_kept_copy()));
    let copy = pull_safety_copy_tree(&ctx).unwrap();
    assert_eq!(blob_at(&ctx, copy, "notes.txt"), "uncommitted notes");
}

#[cfg(unix)]
#[test]
fn pull_that_finishes_clean_drops_its_own_copy_and_not_the_entry_stashed_above_it() {
    let ctx = pushed("true");
    upstream_changes_file_txt(&ctx);
    write(&ctx, "file.txt", "elsewhere");
    let elsewhere = git(ctx.repo_path(), &["stash", "create", "stashed elsewhere"]);
    git(ctx.repo_path(), &["checkout", "--", "file.txt"]);
    write(&ctx, "notes.txt", "uncommitted notes");
    let upload_pack = ctx.repo_path().join(".git/stash-then-upload-pack");
    write_program(
        &upload_pack,
        &format!(
            "#!/bin/sh\nenv -u GIT_DIR -u GIT_WORK_TREE -u GIT_INDEX_FILE git -C {} stash store -m 'stashed elsewhere' {elsewhere}\nexec git-upload-pack \"$@\"\n",
            shell_quote(ctx.repo_path())
        ),
    );
    ctx.set_config(&[(
        "remote.origin.uploadpack",
        &upload_pack.display().to_string(),
    )]);

    ctx.remote().pull(Some(PullStrategy::Rebase)).unwrap();

    assert_eq!(stash_names(&ctx), ["stashed elsewhere"]);
    assert_eq!(read(&ctx, "notes.txt"), "uncommitted notes");
}

use trunk_git::test_repo::git;
use trunk_review::anchor::Side;
use trunk_review::reviewdb;
use trunk_review::target::Scope;

use crate::common::context::TestContext;
use crate::review_follow::fixtures::clones::{BASE, amend_line_four, behind_upstream, commit_at};
use crate::review_follow::fixtures::comments::{comment_on, comment_with, thread};
use crate::review_follow::fixtures::rechecks::{follow, full_recheck, recheck, ref_recheck};

#[test]
fn a_thread_whose_own_line_changed_follows_and_stays_stale_through_the_full_recheck() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    amend_line_four(&ctx, "FOUR");
    let amended = commit_at(&ctx, "HEAD");

    follow(&store, &ctx);
    full_recheck(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    assert_eq!(followed.anchor.unwrap().commit_oid, amended);
    assert!(followed.stale);
}

#[test]
fn a_thread_whose_own_line_changed_stays_stale_through_the_ref_recheck() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    amend_line_four(&ctx, "FOUR");

    follow(&store, &ctx);
    ref_recheck(&store, &ctx);

    assert!(thread(&store, &ctx, &id).stale);
}

#[test]
fn following_back_onto_the_original_commit_clears_the_stale_marker() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    amend_line_four(&ctx, "FOUR");
    follow(&store, &ctx);
    git(
        ctx.repo_path(),
        &["reset", "--quiet", "--keep", &written_on.to_string()],
    );

    follow(&store, &ctx);
    recheck(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    let anchor = followed.anchor.unwrap();
    assert_eq!(anchor.commit_oid, written_on);
    assert_eq!((anchor.lines.start_line, anchor.lines.end_line), (4, 4));
    assert!(!followed.stale);
}

#[test]
fn a_thread_whose_lines_are_untouched_follows_unmarked_when_other_files_of_its_commit_changed() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    std::fs::write(ctx.repo_path().join("b.txt"), "another file\n").unwrap();
    git(ctx.repo_path(), &["add", "b.txt"]);
    git(
        ctx.repo_path(),
        &["commit", "--quiet", "--amend", "--no-edit"],
    );
    let amended = commit_at(&ctx, "HEAD");

    follow(&store, &ctx);
    recheck(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    assert_eq!(followed.anchor.unwrap().commit_oid, amended);
    assert!(!followed.stale);
}

#[test]
fn a_thread_whose_file_became_a_submodule_on_the_copy_follows_as_changed() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    git(ctx.repo_path(), &["rm", "--quiet", "--cached", "a.txt"]);
    git(
        ctx.repo_path(),
        &[
            "update-index",
            "--add",
            "--cacheinfo",
            &format!("160000,{},a.txt", "1".repeat(40)),
        ],
    );
    git(
        ctx.repo_path(),
        &["commit", "--quiet", "--amend", "--no-edit"],
    );
    let amended = commit_at(&ctx, "HEAD");

    let moved = follow(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    assert_eq!(moved, 1);
    assert_eq!(followed.anchor.unwrap().commit_oid, amended);
    assert!(followed.stale);
}

#[test]
fn a_thread_is_judged_against_the_commit_it_was_written_on_through_every_later_follow() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_on(&store, &ctx, written_on, 4);
    amend_line_four(&ctx, "FOUR");
    follow(&store, &ctx);
    std::fs::write(ctx.repo_path().join("b.txt"), "b\n").unwrap();
    git(ctx.repo_path(), &["add", "b.txt"]);
    git(
        ctx.repo_path(),
        &["commit", "--quiet", "--amend", "--no-edit"],
    );
    follow(&store, &ctx);
    amend_line_four(&ctx, "four");

    follow(&store, &ctx);

    assert!(!thread(&store, &ctx, &id).stale);
}

#[test]
fn a_thread_on_the_before_side_is_judged_by_the_parent_the_rewrite_kept() {
    let ctx = TestContext::builder()
        .with_file("a.txt", BASE)
        .with_commit("base")
        .with_file("a.txt", "one\nTWO\nthree\n")
        .with_commit("local shouts two")
        .build();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_with(&store, &ctx, written_on, Side::Old, (2, 2), Scope::Lines);
    std::fs::write(ctx.repo_path().join("a.txt"), "one\n2\nthree\n").unwrap();
    git(
        ctx.repo_path(),
        &["commit", "--quiet", "--amend", "--no-edit", "--all"],
    );

    follow(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    assert_eq!(followed.anchor.unwrap().commit_oid, commit_at(&ctx, "HEAD"));
    assert!(!followed.stale);
}

#[test]
fn a_whole_file_thread_goes_stale_when_a_pull_with_rebase_changed_its_file() {
    let ctx = behind_upstream();
    let store = reviewdb::open(ctx.data_dir()).unwrap();
    let written_on = commit_at(&ctx, "HEAD");
    let id = comment_with(
        &store,
        &ctx,
        written_on,
        Side::New,
        (1, 4),
        Scope::WholeFile,
    );
    git(ctx.repo_path(), &["pull", "--rebase", "--quiet"]);

    follow(&store, &ctx);

    let followed = thread(&store, &ctx, &id);
    assert_eq!(followed.anchor.unwrap().commit_oid, commit_at(&ctx, "HEAD"));
    assert!(followed.stale);
}

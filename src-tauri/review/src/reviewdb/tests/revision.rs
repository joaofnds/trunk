use crate::reviewdb::drafts;
use crate::reviewdb::tests::fixtures::anchored_threads::a_thread_on_a_workdir_snapshot;
use crate::test_review::ReviewRepo;

#[test]
fn a_submitted_comment_moves_the_revision() {
    let repo = ReviewRepo::empty();
    let before = repo.revision();

    repo.comment("bump");

    assert!(repo.revision() > before);
}

#[test]
fn saving_a_draft_leaves_the_revision_alone() {
    let repo = ReviewRepo::empty();
    let before = repo.revision();

    repo.autosave_a_draft();

    assert_eq!(repo.revision(), before);
}

#[test]
fn discarding_a_draft_leaves_the_revision_alone() {
    let repo = ReviewRepo::empty();
    repo.autosave_a_draft();
    let before = repo.revision();

    drafts::discard(&repo.store, &repo.canonical).unwrap();

    assert_eq!(repo.revision(), before);
}

/// The watcher fires on writes to `.git` too, so a pass that moved no thread must not make
/// every window fetch every thread again.
#[test]
fn a_staleness_pass_that_changes_nothing_leaves_the_revision_alone() {
    let (repo, _) = a_thread_on_a_workdir_snapshot();
    let before = repo.revision();

    repo.recompute_stale();

    assert_eq!(repo.revision(), before);
}

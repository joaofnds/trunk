use trunk_git::commit_id::CommitId;
use trunk_git::test_repo::delete_loose_object;

use crate::follow::tests::fixtures::following::{line, line_before, whole_file};
use crate::follow::tests::fixtures::rewriting::{behind_upstream, over_an_edit};

#[test]
fn a_thread_whose_own_line_changed_follows_and_stays_stale_through_the_full_recheck() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let amended = repo.amend_to_hold("one\ntwo\nthree\nFOUR\n");

    repo.follow();
    repo.recompute_stale();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target, line(amended, 4));
    assert!(followed.stale);
}

#[test]
fn a_thread_whose_own_line_changed_stays_stale_through_the_ref_recheck() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    repo.amend_to_hold("one\ntwo\nthree\nFOUR\n");

    repo.follow();
    repo.recompute_refs();

    assert!(repo.thread(&id).thread.stale);
}

#[test]
fn following_back_onto_the_original_commit_clears_the_stale_marker() {
    let repo = behind_upstream();
    let written_on = repo.context.id_of("HEAD");
    let id = repo.comment_on_line(written_on, 4);
    repo.amend_to_hold("one\ntwo\nthree\nFOUR\n");
    repo.follow();
    repo.go_back_to(written_on);

    repo.follow();
    repo.recompute_stale();
    repo.recompute_refs();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target, line(written_on, 4));
    assert!(!followed.stale);
}

#[test]
fn a_thread_whose_lines_are_untouched_follows_unmarked_when_other_files_of_its_commit_changed() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let amended = repo.amend_adding("b.txt");

    repo.follow();
    repo.recompute_stale();
    repo.recompute_refs();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target, line(amended, 4));
    assert!(!followed.stale);
}

#[test]
fn a_thread_whose_file_became_a_submodule_on_the_copy_follows_as_changed() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let submodule = format!("160000,{},a.txt", CommitId::repeating('1'));
    repo.git(&["rm", "--quiet", "--cached", "a.txt"]);
    repo.git(&["update-index", "--add", "--cacheinfo", &submodule]);
    let amended = repo.amend();

    repo.follow();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target.commit(), Some(amended));
    assert!(followed.stale);
}

#[test]
fn a_thread_is_judged_against_the_commit_it_was_written_on_through_every_later_follow() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    repo.amend_to_hold("one\ntwo\nthree\nFOUR\n");
    repo.follow();
    repo.amend_adding("b.txt");
    repo.follow();
    repo.amend_to_hold("one\ntwo\nthree\nfour\n");

    repo.follow();

    assert!(!repo.thread(&id).thread.stale);
}

#[test]
fn a_thread_on_the_before_side_is_judged_by_the_parent_the_rewrite_kept() {
    let repo = over_an_edit("one\ntwo\nthree\n", "one\nTWO\nthree\n");
    let id = repo.comment_on_code(line_before(repo.context.id_of("HEAD"), 2));
    let amended = repo.amend_to_hold("one\n2\nthree\n");

    repo.follow();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target, line_before(amended, 2));
    assert!(!followed.stale);
}

#[test]
fn a_whole_file_thread_goes_stale_when_a_pull_with_rebase_changed_its_file() {
    let repo = behind_upstream();
    let id = repo.comment_on_code(whole_file(repo.context.id_of("HEAD"), 1..=4));
    let replayed = repo.pull_with_rebase();

    repo.follow();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target.commit(), Some(replayed));
    assert!(followed.stale);
}

#[test]
fn a_changed_thread_stays_stale_once_the_commit_it_was_written_on_is_collected() {
    let repo = behind_upstream();
    let written_on = repo.context.id_of("HEAD");
    let id = repo.comment_on_line(written_on, 4);
    repo.amend_to_hold("one\ntwo\nthree\nFOUR\n");
    repo.follow();
    delete_loose_object(&repo.context.repo(), written_on.oid());
    repo.amend_adding("b.txt");

    repo.follow();

    assert!(repo.thread(&id).thread.stale);
}

#[test]
fn a_thread_whose_file_reads_as_binary_on_the_copy_follows_as_changed() {
    let repo = behind_upstream();
    let id = repo.comment_on_line(repo.context.id_of("HEAD"), 4);
    let amended = repo.amend_to_hold("one\ntwo\nthree\n\0\n");

    repo.follow();

    let followed = repo.thread(&id).thread;
    assert_eq!(followed.target.commit(), Some(amended));
    assert!(followed.stale);
}

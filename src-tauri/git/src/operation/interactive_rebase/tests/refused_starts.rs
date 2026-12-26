use std::fs;
use std::process::Command;

use git2::Repository;

use super::fixture::{
    dropped, four_commits, list_from, picked, squashed, start_from, start_over, with_a_merge,
};
use crate::commit_id::CommitId;
use crate::error::Code;
use crate::git_process::on_path;
use crate::operation::interactive_rebase::start;
use crate::test_repo::stops::{is_rebasing, merge_stopped_on_a_conflict};
use crate::test_repo::{TestRepository, commit_files, commit_what_is_staged};

const REFUSES_TO_ABORT: &str = r#"
case "$*" in
    *--abort) echo "abort refused" >&2; exit 1 ;;
    *) exec git "$@" ;;
esac
"#;

fn git_that_will_not_abort(repo: &Repository) -> Command {
    let git = on_path(repo);
    let mut shell = Command::new("/bin/sh");
    shell
        .current_dir(repo.workdir().unwrap())
        .args(["-c", REFUSES_TO_ABORT, "git"])
        .args(git.get_args());

    shell
}

fn assert_untouched(repository: &TestRepository, before: CommitId) {
    assert!(!is_rebasing(repository));
    repository.assert_head_at("main");
    assert_eq!(repository.id_of("HEAD"), before);
}

#[test]
fn over_a_base_the_repository_does_not_have() {
    let (repository, [.., c4]) = four_commits();

    let refused = start_over(&repository, CommitId::repeating('a'), &[picked(c4)]).unwrap_err();

    assert_eq!(refused.code, Code::GitNotFound);
    assert_untouched(&repository, c4);
}

#[test]
fn where_a_commit_landed_after_the_list_opened() {
    let (repository, [.., c4]) = four_commits();
    let listed = list_from(&repository, c4).unwrap();
    commit_files(&repository.repo(), &[("later.txt", Some("later"))]);
    let landed = repository.id_of("HEAD");

    let refused = start_from(&repository, &listed, &[picked(c4)]).unwrap_err();

    assert_eq!(refused.code, Code::RebaseTodoStale);
    assert_eq!(
        refused.message,
        "The branch changed after its commits were read"
    );
    assert_untouched(&repository, landed);
}

#[test]
fn where_a_commit_landed_while_it_waited() {
    let (repository, [.., c4]) = four_commits();
    let listed = list_from(&repository, c4).unwrap();

    let refused = repository
        .act_while_another_writer(
            |_| (),
            |repo, ()| commit_what_is_staged(repo),
            || start_from(&repository, &listed, &[picked(c4)]),
        )
        .unwrap_err();

    assert_eq!(refused.code, Code::RebaseTodoStale);
    assert_eq!(repository.commit_at("HEAD").summary, "Committed meanwhile");
}

#[test]
fn where_another_program_committed_just_before_git_starts() {
    let (repository, [.., c4]) = four_commits();
    let listed = list_from(&repository, c4).unwrap();

    let refused = start(
        &repository.repo(),
        &listed.source,
        listed.base_oid,
        &[picked(c4)],
        |repo| {
            commit_what_is_staged(repo);
            on_path(repo)
        },
    )
    .unwrap_err();

    assert_eq!(refused.code, Code::RebaseTodoStale);
    assert_eq!(repository.commit_at("HEAD").summary, "Committed meanwhile");
}

#[test]
fn where_the_branch_was_deleted() {
    let (repository, [.., c4]) = four_commits();
    let listed = list_from(&repository, c4).unwrap();
    fs::remove_file(repository.repo_path().join(".git/refs/heads/main")).unwrap();

    let refused = start_from(&repository, &listed, &[picked(c4)]).unwrap_err();

    assert_eq!(refused.code, Code::RebaseTodoStale);
}

#[test]
fn say_why_the_branch_cannot_be_read() {
    let (repository, [.., c4]) = four_commits();
    let listed = list_from(&repository, c4).unwrap();
    repository.write(".git/refs/heads/main", "damaged\n");

    let refused = start_from(&repository, &listed, &[picked(c4)]).unwrap_err();

    assert_eq!(refused.code, Code::GitError);
}

#[test]
fn where_the_list_has_a_commit_twice() {
    let (repository, [_, c2, c3, c4]) = four_commits();

    let refused = start_over(&repository, c2, &[picked(c3), picked(c4), picked(c3)]).unwrap_err();

    assert_eq!(refused.code, Code::RebaseTodoStale);
    assert_untouched(&repository, c4);
}

#[test]
fn where_the_list_has_a_commit_from_outside_the_range() {
    let (repository, [_, c2, c3, c4]) = four_commits();

    let refused = start_over(&repository, c2, &[picked(c3), picked(c4), picked(c2)]).unwrap_err();

    assert_eq!(refused.code, Code::RebaseTodoStale);
    assert_untouched(&repository, c4);
}

#[test]
fn where_the_list_leaves_out_a_commit() {
    let (repository, [_, c2, _, c4]) = four_commits();

    let refused = start_over(&repository, c2, &[picked(c4)]).unwrap_err();

    assert_eq!(refused.code, Code::RebaseTodoStale);
    assert_untouched(&repository, c4);
}

#[test]
fn where_the_list_leaves_out_a_merge() {
    let repository = with_a_merge();
    let [first, second, last] = ["HEAD~3", "HEAD~2", "HEAD"].map(|name| repository.id_of(name));
    let merged = repository.id_of("side");

    let refused = start_over(
        &repository,
        first,
        &[picked(second), picked(merged), picked(last)],
    )
    .unwrap_err();

    assert_eq!(refused.code, Code::RebaseHasMerge);
    assert_untouched(&repository, last);
}

#[test]
fn over_an_edit_git_would_lose() {
    let (repository, [_, _, c3, c4]) = four_commits();
    repository.set_config(&[("rebase.autoStash", "false")]);
    repository.write("c1.txt", "an edit");

    let refused = start_over(&repository, c3, &[picked(c4)]).unwrap_err();

    assert_eq!(refused.code, Code::RebaseError);
    assert_untouched(&repository, c4);
    repository.assert_file_content("c1.txt", "an edit");
}

#[test]
fn while_a_merge_is_stopped_on_a_conflict() {
    let repository = merge_stopped_on_a_conflict();
    let [base, last] = ["HEAD~1", "HEAD"].map(|name| repository.id_of(name));

    let refused = start_over(&repository, base, &[picked(last)]).unwrap_err();

    assert_eq!(refused.code, Code::RebaseError);
    assert_untouched(&repository, last);
}

/// Git has started the rebase by the time it reads the list, and leaves it under way.
#[test]
fn undo_the_rebase_whose_list_git_will_not_run() {
    let (repository, [_, c2, c3, c4]) = four_commits();

    let refused = start_over(&repository, c2, &[squashed(c3), picked(c4)]).unwrap_err();

    assert_eq!(refused.code, Code::RebaseError);
    assert_untouched(&repository, c4);
}

#[test]
fn say_that_the_rebase_is_still_under_way_where_git_will_not_undo_it() {
    let (repository, [_, _, c3, c4]) = four_commits();
    let listed = list_from(&repository, c3).unwrap();

    let refused = start(
        &repository.repo(),
        &listed.source,
        listed.base_oid,
        &[squashed(c3), picked(c4)],
        git_that_will_not_abort,
    )
    .unwrap_err();

    let (why, still_there) = refused.message.split_once("\n\n").unwrap();
    assert!(why.contains("squash"), "{why}");
    assert_eq!(
        still_there,
        "The rebase could not be undone, so it is still in progress: abort refused"
    );
}

/// Its first commits may already be in place by then, so the user goes on from there.
#[test]
fn keep_the_rebase_that_a_file_stands_in_the_way_of() {
    let (repository, [_, c2, c3, c4]) = four_commits();
    commit_files(&repository.repo(), &[("c4.txt", None)]);
    let removes_it = repository.id_of("HEAD");
    repository.write("c4.txt", "mine");

    let refused = start_over(
        &repository,
        c2,
        &[dropped(c3), picked(c4), picked(removes_it)],
    )
    .unwrap_err();

    assert_eq!(refused.code, Code::RebaseError);
    assert!(refused.message.contains("c4.txt"), "{refused:?}");
    assert!(is_rebasing(&repository));
    repository.assert_file_content("c4.txt", "mine");
}

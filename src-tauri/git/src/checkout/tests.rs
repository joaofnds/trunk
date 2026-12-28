mod edited_files;

use edited_files::refusal_over_edits_to;

use super::commit;
use crate::error::Code;
use crate::git_process::on_path;
use crate::test_repo::histories::{TwoCommits, two_commits};
#[cfg(unix)]
use crate::test_repo::interrupted::stop_rebasing_to_edit;
use crate::test_repo::{stage, told_of_the_failed_hook, unstage_everything};

#[test]
fn detaches_head_at_the_commit() {
    let TwoCommits {
        repository, first, ..
    } = two_commits();

    commit(&repository.repo(), first, on_path).unwrap();

    assert!(repository.repo().head_detached().unwrap());
    assert_eq!(repository.id_of("HEAD"), first);
}

#[test]
fn carries_a_change_the_commit_does_not_touch() {
    let TwoCommits {
        repository, first, ..
    } = two_commits();
    stage(&repository.repo(), &[("file.txt", "staged edit")]);
    repository.write("file.txt", "unstaged edit");

    commit(&repository.repo(), first, on_path).unwrap();

    assert_eq!(repository.id_of("HEAD"), first);
    assert_eq!(repository.staged_content("file.txt"), "staged edit");
    repository.assert_file_content("file.txt", "unstaged edit");
}

/// The first commit has no second.txt, so checking it out would delete the user's edit.
#[test]
fn refuses_a_change_it_would_overwrite() {
    let TwoCommits {
        repository,
        first,
        second,
    } = two_commits();
    repository.write("second.txt", "edited");

    let err = commit(&repository.repo(), first, on_path).unwrap_err();

    assert_eq!(err.code, Code::DirtyWorkdir);
    assert_eq!(repository.id_of("HEAD"), second);
    repository.assert_file_content("second.txt", "edited");
}

#[test]
fn names_the_file_it_would_overwrite() {
    assert_eq!(
        refusal_over_edits_to(&["a.txt"]),
        "Checking this out would overwrite your uncommitted changes to a.txt. \
         Commit them first, or stage and stash them."
    );
}

#[test]
fn names_every_file_it_would_overwrite() {
    assert_eq!(
        refusal_over_edits_to(&["a.txt", "b c.txt", "d/e.txt"]),
        "Checking this out would overwrite your uncommitted changes to a.txt, b c.txt and d/e.txt. \
         Commit them first, or stage and stash them."
    );
}

#[test]
fn counts_the_files_past_the_first_three() {
    assert_eq!(
        refusal_over_edits_to(&["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"]),
        "Checking this out would overwrite your uncommitted changes to a.txt, b.txt, c.txt and 2 more. \
         Commit them first, or stage and stash them."
    );
}

#[test]
#[cfg(unix)]
fn refuses_while_a_rebase_is_stopped() {
    let TwoCommits {
        repository, first, ..
    } = two_commits();
    stop_rebasing_to_edit(repository.repo_path(), &["HEAD~1"]);
    let stopped_at = repository.id_of("HEAD");

    let err = commit(&repository.repo(), first, on_path).unwrap_err();

    assert_eq!(err.code, Code::CheckoutError);
    assert_eq!(repository.id_of("HEAD"), stopped_at);
}

mod when_another_writer_runs_meanwhile {
    use super::*;

    #[test]
    fn carries_the_file_it_staged_first() {
        let TwoCommits {
            repository, first, ..
        } = two_commits();

        repository
            .act_while_another_writer_stages("a.txt", || commit(&repository.repo(), first, on_path))
            .unwrap();

        assert_eq!(repository.id_of("HEAD"), first);
        assert_eq!(repository.paths_staged_over_head(), ["a.txt"]);
    }

    #[test]
    fn moves_head_before_it_reads_it() {
        let TwoCommits {
            repository, first, ..
        } = two_commits();

        repository
            .act_then_another_writer_at_release(
                |repo| unstage_everything(repo),
                || commit(&repository.repo(), first, on_path),
            )
            .unwrap();

        assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    }
}

#[test]
fn the_commit_is_checked_out_when_the_post_checkout_hook_fails() {
    let TwoCommits {
        repository, first, ..
    } = two_commits();
    repository.fail_after_each_checkout();

    let told = commit(&repository.repo(), first, on_path).unwrap_err();

    assert_eq!(told, told_of_the_failed_hook());
    assert_eq!(repository.id_of("HEAD"), first);
}

mod side_labels;

use std::fs;

use super::fixture::replace_the_incoming_side;
use crate::git_process::on_path;
use crate::operation::rebase;
use crate::ref_name::RefName;
use crate::test_repo::histories::{diverged_on_one_file, on_feature_diverged_on_one_file};
use crate::test_repo::stops::merge_stopped_on_a_conflict;
use crate::test_repo::{TestRepository, git, git_that_stops, keep_git_files};
use side_labels::assert_labels;

#[test]
fn are_the_branches_of_a_merge() {
    let repository = merge_stopped_on_a_conflict();
    keep_git_files(
        &repository.repo(),
        &[("MERGE_MSG", "Merge branch 'feature'\n")],
    );

    assert_labels(&repository, "main", Some("feature"));
}

#[test]
fn keep_the_apostrophe_in_the_name_of_a_branch() {
    let repository = merge_stopped_on_a_conflict();
    git(
        repository.repo_path(),
        &["branch", "dev's-feature", "feature"],
    );
    keep_git_files(
        &repository.repo(),
        &[("MERGE_MSG", "Merge branch 'dev's-feature' into release'\n")],
    );

    assert_labels(&repository, "main", Some("dev's-feature"));
}

#[test]
fn have_the_commit_for_a_branch_that_moved_since() {
    let repository = merge_stopped_on_a_conflict();
    keep_git_files(
        &repository.repo(),
        &[("MERGE_MSG", "Merge branch 'feature'\n")],
    );
    let merged = repository.id_of("feature").short();
    git(
        repository.repo_path(),
        &["branch", "--force", "feature", "main"],
    );

    assert_labels(&repository, "main", Some(&merged));
}

#[test]
fn are_the_commits_of_a_rebase() {
    let repository = on_feature_diverged_on_one_file();
    let [onto, replayed] = ["main", "feature"].map(|name| repository.id_of(name).short());
    rebase::start(&repository.repo(), &RefName("main".to_owned()), on_path).unwrap();

    assert_labels(&repository, &onto, Some(&format!("Replaying {replayed}")));
}

#[test]
fn are_the_branch_and_the_commit_picked_onto_it() {
    let repository = diverged_on_one_file();
    let picked = repository.id_of("feature").short();
    git_that_stops(repository.repo_path(), &["cherry-pick", "feature"]);

    assert_labels(&repository, "main", Some(&picked));
}

#[test]
fn are_the_branch_and_what_stood_before_the_commit_a_revert_takes_back() {
    let repository = TestRepository::builder()
        .with_file("file.txt", "first")
        .with_commit("First commit")
        .with_file("file.txt", "second")
        .with_commit("Second commit")
        .with_file("file.txt", "third")
        .with_commit("Third commit")
        .build();
    let reverted = repository.id_of("HEAD~1").short();
    git_that_stops(repository.repo_path(), &["revert", &reverted]);

    assert_labels(&repository, "main", Some(&format!("Before {reverted}")));
}

#[test]
fn leave_out_the_side_the_user_edited() {
    let repository = merge_stopped_on_a_conflict();
    let conflicted = fs::read_to_string(repository.repo_path().join("file.txt")).unwrap();
    repository.write(
        "file.txt",
        conflicted.replace("feature content", "locally typed"),
    );

    assert_labels(&repository, "main", None);
}

/// A stashed change that conflicts is a side no commit has.
#[test]
fn leave_out_a_side_no_commit_has() {
    let repository = merge_stopped_on_a_conflict();
    replace_the_incoming_side(&repository, b"never committed");
    repository.write(
        "file.txt",
        "<<<<<<< HEAD\nmain content\n=======\nnever committed\n>>>>>>> feature\n",
    );

    assert_labels(&repository, "main", None);
}

/// The index does not say which of the merged commits a side is from.
#[test]
fn leave_out_the_incoming_side_of_a_merge_of_several_branches() {
    let repository = merge_stopped_on_a_conflict();
    let [first, second] = ["feature", "main~1"].map(|name| repository.id_of(name));
    keep_git_files(
        &repository.repo(),
        &[("MERGE_HEAD", &format!("{first}\n{second}\n"))],
    );

    assert_labels(&repository, "main", None);
}

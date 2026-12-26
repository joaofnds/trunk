use std::fs;

use git2::Repository;
use tempfile::TempDir;

use super::DiffStat;
use crate::test_repo::{
    RepositoryBuilder, commit_files, fixture, head_commit, leave_out, mark_intent_to_add, stage,
};

fn of_head(repo: &Repository) -> DiffStat {
    DiffStat::of_commit(repo, head_commit(repo).into()).unwrap()
}

#[test]
fn a_commit_counts_the_lines_it_added_and_removed() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("alpha\nbeta\ngamma\n"))]);
    commit_files(&repo, &[("a", Some("alpha\nBETA\ngamma\ndelta\n"))]);

    assert_eq!(
        of_head(&repo),
        DiffStat {
            insertions: 2,
            deletions: 1,
            files_changed: 1,
        }
    );
}

#[test]
fn a_root_commit_adds_every_line_it_holds() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\nthree\n"))]);

    assert_eq!(
        of_head(&repo),
        DiffStat {
            insertions: 3,
            deletions: 0,
            files_changed: 1,
        }
    );
}

#[test]
fn a_merge_counts_what_it_changed_on_its_first_parent() {
    let dir: TempDir = RepositoryBuilder::new()
        .with_file("ours", "1\n")
        .with_commit("base")
        .with_branch("feature")
        .checkout("feature")
        .with_file("theirs", "1\n")
        .with_commit("theirs")
        .checkout("main")
        .with_file("ours", "1\n2\n3\n")
        .with_commit("ours")
        .merge("feature")
        .build();
    let repo = Repository::open(dir.path()).unwrap();

    assert_eq!(
        of_head(&repo),
        DiffStat {
            insertions: 1,
            deletions: 0,
            files_changed: 1,
        }
    );
}

#[test]
fn a_renamed_file_counts_as_one_file_with_no_lines() {
    let lines = "1\n2\n3\n4\n5\n";
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("old", Some(lines))]);
    commit_files(&repo, &[("old", None), ("new", Some(lines))]);

    assert_eq!(
        of_head(&repo),
        DiffStat {
            insertions: 0,
            deletions: 0,
            files_changed: 1,
        }
    );
}

#[test]
fn a_binary_file_counts_as_one_file_with_no_lines() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("binary", Some("\0\n\u{1}\n"))]);

    assert_eq!(
        of_head(&repo),
        DiffStat {
            insertions: 0,
            deletions: 0,
            files_changed: 1,
        }
    );
}

mod of_the_working_tree {
    use super::*;

    fn write(repo: &Repository, name: &str, contents: &str) {
        fs::write(repo.workdir().unwrap().join(name), contents).unwrap();
    }

    #[test]
    fn counts_staged_unstaged_and_untracked_changes_together() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("a1\n")), ("b", Some("b1\nb2\nb3\n"))]);
        stage(&repo, &[("a", "a1\na2\n")]);
        write(&repo, "b", "b1\nCHANGED\nb3\n");
        write(&repo, "new", "n1\nn2\n");

        assert_eq!(
            DiffStat::of_working_tree(&repo).unwrap(),
            DiffStat {
                insertions: 4,
                deletions: 1,
                files_changed: 3,
            }
        );
    }

    #[test]
    fn counts_a_file_changed_both_staged_and_unstaged_once() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        stage(&repo, &[("a", "1\nstaged\n")]);
        write(&repo, "a", "1\nstaged\nunstaged\n");

        assert_eq!(
            DiffStat::of_working_tree(&repo).unwrap(),
            DiffStat {
                insertions: 2,
                deletions: 0,
                files_changed: 1,
            }
        );
    }

    #[test]
    fn counts_an_empty_file_marked_intent_to_add() {
        let (_dir, repo) = fixture();
        write(&repo, "new", "");
        mark_intent_to_add(&repo, "new");

        assert_eq!(
            DiffStat::of_working_tree(&repo).unwrap(),
            DiffStat {
                insertions: 0,
                deletions: 0,
                files_changed: 1,
            }
        );
    }

    #[test]
    fn passes_over_a_file_a_sparse_checkout_leaves_out() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("left-out", Some("1\n2\n"))]);
        leave_out(&repo, "left-out");

        assert_eq!(
            DiffStat::of_working_tree(&repo).unwrap(),
            DiffStat {
                insertions: 0,
                deletions: 0,
                files_changed: 0,
            }
        );
    }
}

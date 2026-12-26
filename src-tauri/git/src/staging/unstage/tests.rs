mod fixtures;

use std::fs;
use std::os::unix::fs::symlink;

use git2::Repository;

use super::{unstage_all, unstage_paths};
use crate::error::{Code, TrunkError};
use crate::git_process;
use crate::status::{Change, WorkingTree, working_tree};
use crate::test_repo::histories::one_commit;
use crate::test_repo::lookalikes::{self, NOT_UTF8, READS_THE_SAME};
use crate::test_repo::{
    ChangedPaths, code, commit_files, conflict, file, fixture, replace_with_a_directory, stage,
    stage_move, stage_path,
};
use fixtures::with_a_folder_staged_in_a_files_place;

fn stage_paths(repo: &Repository, paths: &[&str]) -> Result<(), TrunkError> {
    crate::staging::stage_paths(repo, paths, git_process::on_path)
}

#[test]
fn unstaging_a_staged_change_moves_it_back_to_the_unstaged_side() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage(&repo, &[("a", "2\n")]);

    unstage_paths(&repo, &["a"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            unstaged: vec![file("a", Change::Modified)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn unstaging_a_file_on_a_branch_with_no_commit_leaves_it_untracked() {
    let (_dir, repo) = fixture();
    stage(&repo, &[("a", "1\n")]);

    unstage_paths(&repo, &["a"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            unstaged: vec![file("a", Change::New)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn unstaging_a_file_head_does_not_have_leaves_it_untracked() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage(&repo, &[("b", "1\n")]);

    unstage_paths(&repo, &["b"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            unstaged: vec![file("b", Change::New)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn unstaging_a_staged_rename_puts_back_the_file_it_came_from() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("old", Some(&"the same lines\n".repeat(20)))]);
    stage_move(&repo, "old", "new");

    unstage_paths(&repo, &["new"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            unstaged: vec![file("new", Change::New), file("old", Change::Deleted)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn unstaging_the_name_a_file_was_moved_from_puts_it_back_beside_the_new_name() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("old", Some(&"the same lines\n".repeat(20)))]);
    stage_move(&repo, "old", "new");

    unstage_paths(&repo, &["old"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            staged: vec![file("new", Change::New)],
            unstaged: vec![file("old", Change::Deleted)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn unstaging_a_moved_file_takes_out_the_link_staged_under_its_old_name() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("old", Some(&"the same lines\n".repeat(20)))]);
    stage_move(&repo, "old", "new");
    symlink("new", dir.path().join("old")).unwrap();
    stage_path(&repo, "old");

    unstage_paths(&repo, &["new"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            unstaged: vec![file("new", Change::New), file("old", Change::Typechange)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn unstaging_a_staged_deletion_puts_the_file_back_in_the_index() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    fs::remove_file(dir.path().join("a")).unwrap();
    stage_paths(&repo, &["a"]).unwrap();

    unstage_paths(&repo, &["a"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            unstaged: vec![file("a", Change::Deleted)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn unstaging_a_name_that_reads_as_a_pattern_leaves_the_names_it_matches_staged() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a*", Some("1\n")), ("ab", Some("1\n"))]);
    stage(&repo, &[("a*", "2\n"), ("ab", "2\n")]);

    unstage_paths(&repo, &["a*"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap().staged,
        [file("ab", Change::Modified)]
    );
}

#[test]
fn unstaging_refuses_a_file_that_would_drop_another_path_from_the_index() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("item", Some("1\n"))]);
    replace_with_a_directory(&repo, "item");
    stage_paths(&repo, &["item", "item/nested"]).unwrap();

    let unstaged = code(unstage_paths(&repo, &["item"]));

    assert_eq!(
        (unstaged, working_tree(&repo).unwrap().staged),
        (
            Err(Code::IndexConflict),
            vec![
                file("item", Change::Deleted),
                file("item/nested", Change::New)
            ]
        )
    );
}

#[test]
fn unstaging_a_file_a_folder_replaced_refuses_while_the_folders_files_stay_out_of_the_selection() {
    let repository = with_a_folder_staged_in_a_files_place();

    let unstaged = code(unstage_paths(&repository.repo(), &["item"]));

    assert_eq!(
        (unstaged, repository.changed_paths().staged),
        (
            Err(Code::IndexConflict),
            vec!["item".to_owned(), "item/nested".to_owned()]
        )
    );
}

#[test]
fn unstaging_a_file_a_folder_replaced_with_the_folders_files_puts_the_file_back() {
    let repository = with_a_folder_staged_in_a_files_place();

    unstage_paths(&repository.repo(), &["item", "item/nested"]).unwrap();

    assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
}

#[test]
fn unstaging_refuses_a_file_with_a_conflict_and_leaves_the_conflict() {
    let (_dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

    let unstaged = code(unstage_paths(&repo, &["a"]));

    assert_eq!(
        (unstaged, working_tree(&repo).unwrap().conflicted),
        (
            Err(Code::FileConflicted),
            vec![file("a", Change::Conflicted)]
        )
    );
}

#[test]
fn unstaging_no_files_leaves_every_change_staged() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage(&repo, &[("a", "2\n")]);

    unstage_paths(&repo, &[] as &[&str]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            staged: vec![file("a", Change::Modified)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn unstaging_a_name_that_is_not_utf8_leaves_the_file_whose_name_reads_the_same() {
    let repository = lookalikes::both_staged();

    unstage_paths(&repository.repo(), &[NOT_UTF8]).unwrap();

    assert_eq!(repository.paths_staged_over_head(), [READS_THE_SAME]);
}

#[test]
fn unstaging_waits_for_another_writer_and_keeps_what_it_staged() {
    let repository = one_commit();
    stage(&repository.repo(), &[("b", "1\n")]);

    repository
        .act_while_another_writer_stages("a", || unstage_paths(&repository.repo(), &["b"]))
        .unwrap();

    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: vec!["a".to_owned()],
            unstaged: vec!["b".to_owned()],
        }
    );
}

mod unstaging_every_change {
    use super::*;

    #[test]
    fn moves_them_all_back_to_the_unstaged_side() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        stage(&repo, &[("a", "2\n"), ("b", "1\n")]);

        unstage_all(&repo).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("a", Change::Modified), file("b", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn puts_back_the_file_a_staged_rename_came_from() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("old", Some(&"the same lines\n".repeat(20)))]);
        stage_move(&repo, "old", "new");

        unstage_all(&repo).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("new", Change::New), file("old", Change::Deleted)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn unstages_a_file_named_like_a_comment() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a", Some("1\n"))]);
        stage(&repo, &[("#notes.md", "1\n")]);

        unstage_all(&repo).unwrap();

        assert_eq!(working_tree(&repo).unwrap().staged, []);
    }

    #[test]
    fn unstages_a_file_whose_name_is_not_utf8() {
        let repository = lookalikes::both_staged();

        unstage_all(&repository.repo()).unwrap();

        assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
    }

    #[test]
    fn keeps_a_conflict_for_the_user_to_resolve() {
        let (_dir, repo) = fixture();
        conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);
        stage(&repo, &[("b", "1\n")]);

        unstage_all(&repo).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("b", Change::New)],
                conflicted: vec![file("a", Change::Conflicted)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn leaves_every_file_untracked_before_the_first_commit() {
        let (_dir, repo) = fixture();
        stage(&repo, &[("a", "1\n")]);

        unstage_all(&repo).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("a", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn waits_for_another_writer_and_unstages_what_it_staged() {
        let repository = one_commit();
        stage(&repository.repo(), &[("b", "1\n")]);

        repository
            .act_while_another_writer_stages("a", || unstage_all(&repository.repo()))
            .unwrap();

        assert_eq!(repository.changed_paths().staged, Vec::<String>::new());
    }
}

use std::fs;

use super::{Change, ChangedFile, WorkingTree, working_tree};
use crate::error::Code;
use crate::test_repo::{
    code, commit_files, conflict, file, fixture, replace_with_a_link, stage, stage_link, stage_move,
};

fn renamed(from: &str, to: &str) -> ChangedFile {
    ChangedFile {
        old_path: Some(from.into()),
        ..file(to, Change::Renamed)
    }
}

#[test]
fn lists_each_file_on_the_side_it_changed_on() {
    let (dir, repo) = fixture();
    commit_files(
        &repo,
        &[
            ("both", Some("1\n")),
            ("edited", Some("1\n")),
            ("gone", Some("1\n")),
            ("staged", Some("1\n")),
        ],
    );
    stage(&repo, &[("both", "2\n"), ("staged", "2\n")]);
    fs::write(dir.path().join("both"), "3\n").unwrap();
    fs::write(dir.path().join("edited"), "2\n").unwrap();
    fs::remove_file(dir.path().join("gone")).unwrap();
    fs::write(dir.path().join("untracked"), "u\n").unwrap();

    let tree = working_tree(&repo).unwrap();

    assert_eq!(
        tree,
        WorkingTree {
            staged: vec![
                file("both", Change::Modified),
                file("staged", Change::Modified),
            ],
            unstaged: vec![
                file("both", Change::Modified),
                file("edited", Change::Modified),
                file("gone", Change::Deleted),
                file("untracked", Change::New),
            ],
            conflicted: Vec::new(),
        }
    );
}

#[test]
fn a_file_replaced_by_a_link_is_unstaged_as_a_typechange() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    replace_with_a_link(&repo, "a", "elsewhere");

    let tree = working_tree(&repo).unwrap();

    assert_eq!(tree.unstaged, [file("a", Change::Typechange)]);
}

#[test]
fn a_file_staged_as_a_link_is_staged_once_as_a_typechange() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage_link(&repo, "a", "elsewhere");

    let tree = working_tree(&repo).unwrap();

    assert_eq!(tree.staged, [file("a", Change::Typechange)]);
}

#[test]
fn a_link_replaced_by_a_moved_file_is_staged_once_naming_where_the_file_came_from() {
    let (_dir, repo) = fixture();
    let contents = "the same lines\n".repeat(20);
    commit_files(&repo, &[("from", Some(&contents)), ("to", Some("1\n"))]);
    stage_link(&repo, "to", "elsewhere");
    commit_files(&repo, &[]);
    stage_move(&repo, "from", "to");

    let tree = working_tree(&repo).unwrap();

    assert_eq!(
        tree.staged,
        [ChangedFile {
            old_path: Some("from".into()),
            ..file("to", Change::Typechange)
        }]
    );
}

#[test]
fn a_file_staged_on_a_branch_with_no_commit_is_staged_as_new() {
    let (_dir, repo) = fixture();
    stage(&repo, &[("first", "1\n")]);

    let tree = working_tree(&repo).unwrap();

    assert_eq!(tree.staged, [file("first", Change::New)]);
}

#[test]
fn a_staged_rename_is_staged_once_naming_both_paths() {
    let (_dir, repo) = fixture();
    let contents = "the same lines\n".repeat(20);
    commit_files(&repo, &[("old", Some(&contents))]);
    stage_move(&repo, "old", "new");

    let tree = working_tree(&repo).unwrap();

    assert_eq!(tree.staged, [renamed("old", "new")]);
}

#[test]
fn every_staged_rename_is_paired_past_gits_limit_on_comparisons() {
    let (_dir, repo) = fixture();
    repo.config()
        .unwrap()
        .set_i32("diff.renameLimit", 1)
        .unwrap();
    let names = ["a", "b", "c", "d"];
    let contents = names.map(|name| format!("the lines of {name}\n").repeat(20));
    for (name, contents) in names.iter().zip(&contents) {
        commit_files(&repo, &[(name, Some(contents))]);
    }
    for name in names {
        stage_move(&repo, name, &format!("moved-{name}"));
    }

    let tree = working_tree(&repo).unwrap();

    assert_eq!(
        tree.staged,
        names.map(|name| renamed(name, &format!("moved-{name}")))
    );
}

#[test]
fn a_staged_rename_that_also_edits_the_file_is_staged_as_renamed() {
    let (_dir, repo) = fixture();
    let contents = "the same lines\n".repeat(20);
    commit_files(&repo, &[("old", Some(&contents))]);
    stage_move(&repo, "old", "new");
    stage(&repo, &[("new", &format!("{contents}one more\n"))]);

    let tree = working_tree(&repo).unwrap();

    assert_eq!(tree.staged, [renamed("old", "new")]);
}

#[test]
fn an_unstaged_edit_of_a_staged_rename_is_listed_under_the_new_path() {
    let (dir, repo) = fixture();
    let contents = "the same lines\n".repeat(20);
    commit_files(&repo, &[("old", Some(&contents))]);
    stage_move(&repo, "old", "new");
    fs::write(dir.path().join("new"), "edited\n").unwrap();

    let tree = working_tree(&repo).unwrap();

    assert_eq!(
        tree,
        WorkingTree {
            staged: vec![renamed("old", "new")],
            unstaged: vec![file("new", Change::Modified)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn a_bare_repository_has_no_working_tree_to_list() {
    let dir = tempfile::tempdir().unwrap();
    let bare = git2::Repository::init_bare(dir.path()).unwrap();

    let refused = code(working_tree(&bare));

    assert_eq!(refused, Err(Code::GitBareRepo));
}

#[test]
fn a_conflicted_file_is_listed_only_among_the_conflicts() {
    let (_dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

    let tree = working_tree(&repo).unwrap();

    assert_eq!(
        tree,
        WorkingTree {
            conflicted: vec![file("a", Change::Conflicted)],
            ..WorkingTree::default()
        }
    );
}

mod when_a_sparse_checkout_leaves_a_file_out {
    use super::super::{has_tracked_changes, worktree_dirty};
    use super::*;
    use crate::test_repo::leave_out;

    fn sparse() -> (tempfile::TempDir, git2::Repository) {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("kept", Some("1\n")), ("left-out", Some("1\n"))]);
        leave_out(&repo, "left-out");
        (dir, repo)
    }

    #[test]
    fn nothing_is_listed() {
        let (_dir, repo) = sparse();

        assert_eq!(working_tree(&repo).unwrap(), WorkingTree::default());
    }

    #[test]
    fn a_change_to_another_file_is_listed_alone() {
        let (dir, repo) = sparse();
        fs::write(dir.path().join("kept"), "2\n").unwrap();

        let tree = working_tree(&repo).unwrap();

        assert_eq!(tree.unstaged, [file("kept", Change::Modified)]);
    }

    #[test]
    fn the_worktree_is_clean() {
        let (_dir, repo) = sparse();

        assert!(!worktree_dirty(&repo));
    }

    #[test]
    fn a_pull_has_nothing_to_guard() {
        let (_dir, repo) = sparse();

        assert!(!has_tracked_changes(&repo).unwrap());
    }
}

mod when_a_file_is_marked_with_intent_to_add {
    use super::super::has_changes;
    use super::*;
    use crate::test_repo::mark_intent_to_add;

    fn marked(name: &str, contents: &str) -> (tempfile::TempDir, git2::Repository) {
        let (dir, repo) = fixture();
        commit_files(&repo, &[("kept", Some("1\n"))]);
        fs::write(dir.path().join(name), contents).unwrap();
        mark_intent_to_add(&repo, name);

        (dir, repo)
    }

    #[test]
    fn it_is_new_and_not_staged() {
        let (_dir, repo) = marked("new", "1\n");

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("new", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn it_is_new_when_it_is_empty() {
        let (dir, repo) = marked("empty", "");
        fs::write(dir.path().join("untracked"), "u\n").unwrap();

        assert_eq!(
            working_tree(&repo).unwrap().unstaged,
            [file("empty", Change::New), file("untracked", Change::New)]
        );
    }

    #[test]
    fn it_is_deleted_once_it_is_gone() {
        let (dir, repo) = marked("new", "1\n");
        fs::remove_file(dir.path().join("new")).unwrap();

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                unstaged: vec![file("new", Change::Deleted)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn its_removal_stays_staged_when_head_has_it() {
        let (_dir, repo) = marked("kept", "1\n");

        assert_eq!(
            working_tree(&repo).unwrap(),
            WorkingTree {
                staged: vec![file("kept", Change::Deleted)],
                unstaged: vec![file("kept", Change::New)],
                ..WorkingTree::default()
            }
        );
    }

    #[test]
    fn it_is_a_change() {
        let (_dir, repo) = marked("new", "1\n");

        assert!(has_changes(&repo).unwrap());
    }
}

mod asking_whether_anything_changed {
    use std::fs;

    use super::super::has_changes;
    use super::fixture;

    #[test]
    fn an_untracked_file_is_a_change() {
        let (dir, repo) = fixture();
        fs::write(dir.path().join("untracked"), "u\n").unwrap();

        assert!(has_changes(&repo).unwrap());
    }

    #[test]
    fn a_bare_repository_has_no_working_tree_to_change() {
        let dir = tempfile::tempdir().unwrap();
        let bare = git2::Repository::init_bare(dir.path()).unwrap();

        assert!(!has_changes(&bare).unwrap());
    }

    #[test]
    fn an_index_git_cannot_read_is_an_error_and_never_no_changes() {
        let (_dir, repo) = fixture();
        fs::write(repo.path().join("index"), "damaged").unwrap();

        has_changes(&repo).unwrap_err();
    }
}

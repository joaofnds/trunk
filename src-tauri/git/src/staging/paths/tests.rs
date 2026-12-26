use std::fs;
use std::os::unix::fs::symlink;

use git2::Repository;

use crate::error::{Code, TrunkError};
use crate::git_process;
use crate::staging::unstage_paths;
use crate::status::{Change, WorkingTree, working_tree};
use crate::test_repo::{
    HeldMode, commit_files, conflict, file, fixture, replace_with_a_directory, stage, stage_move,
};

fn stage_paths(repo: &Repository, paths: &[&str]) -> Result<(), TrunkError> {
    super::stage_paths(repo, paths, git_process::on_path)
}

fn code(result: Result<(), TrunkError>) -> Result<(), Code> {
    result.map_err(|error| error.code)
}

#[test]
fn staging_a_modified_file_moves_its_change_to_the_staged_side() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    fs::write(dir.path().join("a"), "2\n").unwrap();

    stage_paths(&repo, &["a"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            staged: vec![file("a", Change::Modified)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn staging_several_files_stages_each_of_them() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n")), ("b", Some("1\n"))]);
    fs::write(dir.path().join("a"), "2\n").unwrap();
    fs::write(dir.path().join("b"), "2\n").unwrap();

    stage_paths(&repo, &["a", "b"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap().staged,
        [file("a", Change::Modified), file("b", Change::Modified)]
    );
}

#[test]
fn staging_a_file_gone_from_the_working_tree_stages_its_deletion() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    fs::remove_file(dir.path().join("a")).unwrap();

    stage_paths(&repo, &["a"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            staged: vec![file("a", Change::Deleted)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn staging_a_link_whose_target_is_gone_stages_the_link() {
    let (dir, repo) = fixture();
    symlink("gone", dir.path().join("link")).unwrap();

    stage_paths(&repo, &["link"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            staged: vec![file("link", Change::New)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn staging_a_file_whose_directory_a_file_replaced_stages_its_deletion() {
    let (dir, repo) = fixture();
    fs::create_dir(dir.path().join("d")).unwrap();
    commit_files(&repo, &[("d/a", Some("1\n"))]);
    fs::remove_dir_all(dir.path().join("d")).unwrap();
    fs::write(dir.path().join("d"), "now a file\n").unwrap();

    stage_paths(&repo, &["d/a"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            staged: vec![file("d/a", Change::Deleted)],
            unstaged: vec![file("d", Change::New)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn staging_a_file_a_directory_replaced_stages_its_deletion() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("item", Some("1\n"))]);
    replace_with_a_directory(&repo, "item");

    stage_paths(&repo, &["item"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            staged: vec![file("item", Change::Deleted)],
            unstaged: vec![file("item/nested", Change::New)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn staging_keeps_what_another_git_staged_since_the_index_was_read() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n")), ("b", Some("1\n"))]);
    fs::write(dir.path().join("a"), "2\n").unwrap();
    working_tree(&repo).unwrap();
    stage(&Repository::open(dir.path()).unwrap(), &[("b", "2\n")]);

    stage_paths(&repo, &["a"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap().staged,
        [file("a", Change::Modified), file("b", Change::Modified)]
    );
}

#[test]
fn staging_a_file_git_cannot_read_refuses_and_stages_nothing() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    let unreadable = dir.path().join("a");
    fs::write(&unreadable, "2\n").unwrap();
    let held = HeldMode::new(&unreadable, 0o000, 0o644);

    let staged = code(stage_paths(&repo, &["a"]));

    drop(held);
    assert_eq!(
        (staged, working_tree(&repo).unwrap().staged),
        (Err(Code::GitError), vec![])
    );
}

#[test]
fn staging_a_file_in_a_directory_that_will_not_open_refuses_and_stages_nothing() {
    let (dir, repo) = fixture();
    fs::create_dir(dir.path().join("d")).unwrap();
    commit_files(&repo, &[("d/a", Some("1\n"))]);
    fs::write(dir.path().join("d/a"), "2\n").unwrap();
    let locked = dir.path().join("d");
    let held = HeldMode::new(&locked, 0o600, 0o755);

    let staged = code(stage_paths(&repo, &["d/a"]));

    drop(held);
    assert_eq!(
        (staged, working_tree(&repo).unwrap().staged),
        (Err(Code::IoError), vec![])
    );
}

#[test]
fn staging_in_a_repository_with_no_working_tree_refuses_for_that_reason() {
    let dir = tempfile::TempDir::new().unwrap();
    let repo = Repository::init_bare(dir.path()).unwrap();

    let staged = code(stage_paths(&repo, &["a"]));

    assert_eq!(staged, Err(Code::BareRepo));
}

#[test]
fn staging_refuses_a_path_that_names_no_repository_file() {
    let (_dir, repo) = fixture();

    let staged = code(stage_paths(&repo, &["../outside"]));

    assert_eq!(staged, Err(Code::InvalidPath));
}

#[test]
fn staging_refuses_a_file_with_a_conflict_and_leaves_the_conflict() {
    let (_dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

    let staged = code(stage_paths(&repo, &["a"]));

    assert_eq!(
        (staged, working_tree(&repo).unwrap().conflicted),
        (
            Err(Code::FileConflicted),
            vec![file("a", Change::Conflicted)]
        )
    );
}

#[test]
fn staging_refuses_a_file_that_would_drop_another_path_from_the_index() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("item", Some("1\n"))]);
    replace_with_a_directory(&repo, "item");

    let staged = code(stage_paths(&repo, &["item/nested"]));

    assert_eq!(
        (staged, working_tree(&repo).unwrap().staged),
        (Err(Code::IndexConflict), vec![])
    );
}

#[test]
fn staging_a_file_with_the_paths_it_would_drop_stages_them_together() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("item", Some("1\n"))]);
    replace_with_a_directory(&repo, "item");

    stage_paths(&repo, &["item", "item/nested"]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap().staged,
        [
            file("item", Change::Deleted),
            file("item/nested", Change::New)
        ]
    );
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

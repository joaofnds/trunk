mod fixtures;

use std::fs;
use std::os::unix::fs::symlink;

use git2::Repository;

use crate::error::Code;
use crate::staging::test_staging::stage_paths;
use crate::status::{Change, WorkingTree, working_tree};
use crate::test_repo::histories::one_commit;
use crate::test_repo::lookalikes::{self, NOT_UTF8, READS_THE_SAME};
use crate::test_repo::{
    ChangedPaths, HeldMode, code, commit_files, conflict, file, fixture, replace_with_a_directory,
    stage,
};
use fixtures::with_a_file_in_a_folders_place;

#[test]
fn staging_a_modified_file_moves_its_change_to_the_staged_side() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    fs::write(dir.path().join("a"), "2\n").unwrap();

    stage_paths(&repo, &["a".into()]).unwrap();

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

    stage_paths(&repo, &["a".into(), "b".into()]).unwrap();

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

    stage_paths(&repo, &["a".into()]).unwrap();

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

    stage_paths(&repo, &["link".into()]).unwrap();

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

    stage_paths(&repo, &["d/a".into()]).unwrap();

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

    stage_paths(&repo, &["item".into()]).unwrap();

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

    stage_paths(&repo, &["a".into()]).unwrap();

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

    let staged = code(stage_paths(&repo, &["a".into()]));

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

    let staged = code(stage_paths(&repo, &["d/a".into()]));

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

    let staged = code(stage_paths(&repo, &["a".into()]));

    assert_eq!(staged, Err(Code::BareRepo));
}

#[test]
fn staging_refuses_a_path_that_names_no_repository_file() {
    let (_dir, repo) = fixture();

    let staged = code(stage_paths(&repo, &["../outside".into()]));

    assert_eq!(staged, Err(Code::InvalidPath));
}

#[test]
fn staging_refuses_a_file_with_a_conflict_and_leaves_the_conflict() {
    let (_dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);

    let staged = code(stage_paths(&repo, &["a".into()]));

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

    let staged = code(stage_paths(&repo, &["item/nested".into()]));

    assert_eq!(
        (staged, working_tree(&repo).unwrap().staged),
        (Err(Code::IndexConflict), vec![])
    );
}

#[test]
fn staging_refuses_a_file_in_a_folders_place_while_the_folders_files_stay_out_of_the_selection() {
    let repository = with_a_file_in_a_folders_place();

    let staged = code(stage_paths(&repository.repo(), &["item".into()]));

    assert_eq!(
        (staged, repository.changed_paths().staged),
        (Err(Code::IndexConflict), vec![])
    );
}

#[test]
fn staging_a_file_in_a_folders_place_with_the_folders_files_stages_them_together() {
    let repository = with_a_file_in_a_folders_place();

    stage_paths(&repository.repo(), &["item".into(), "item/nested".into()]).unwrap();

    assert_eq!(repository.changed_paths().staged, ["item", "item/nested"]);
}

#[test]
fn staging_a_file_with_the_paths_it_would_drop_stages_them_together() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("item", Some("1\n"))]);
    replace_with_a_directory(&repo, "item");

    stage_paths(&repo, &["item".into(), "item/nested".into()]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap().staged,
        [
            file("item", Change::Deleted),
            file("item/nested", Change::New)
        ]
    );
}

#[test]
fn staging_no_files_leaves_every_change_unstaged() {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    fs::write(dir.path().join("a"), "2\n").unwrap();

    stage_paths(&repo, &[]).unwrap();

    assert_eq!(
        working_tree(&repo).unwrap(),
        WorkingTree {
            unstaged: vec![file("a", Change::Modified)],
            ..WorkingTree::default()
        }
    );
}

#[test]
fn staging_a_file_beside_one_with_a_conflict_stages_neither() {
    let (dir, repo) = fixture();
    conflict(&repo, "a", ["base\n", "ours\n", "theirs\n"]);
    fs::write(dir.path().join("b"), "1\n").unwrap();

    let staged = code(stage_paths(&repo, &["b".into(), "a".into()]));

    assert_eq!(
        (staged, working_tree(&repo).unwrap().unstaged),
        (Err(Code::FileConflicted), vec![file("b", Change::New)])
    );
}

#[test]
fn staging_a_name_that_is_not_utf8_leaves_the_file_whose_name_reads_the_same() {
    let repository = lookalikes::both_staged();

    stage_paths(&repository.repo(), &[NOT_UTF8.into()]).unwrap();

    assert_eq!(repository.paths_staged_over_head(), [READS_THE_SAME]);
}

#[cfg(not(target_os = "macos"))]
#[test]
fn staging_an_untracked_name_that_is_not_utf8_leaves_the_file_whose_name_reads_the_same() {
    let repository = lookalikes::both_untracked();

    stage_paths(&repository.repo(), &[NOT_UTF8.into()]).unwrap();

    assert_eq!(
        working_tree(&repository.repo()).unwrap().unstaged,
        [file(READS_THE_SAME, Change::New)]
    );
}

#[test]
fn staging_waits_for_another_writer_and_keeps_what_it_staged() {
    let repository = one_commit();
    repository.write("b", "1\n");

    repository
        .act_while_another_writer_stages("a", || stage_paths(&repository.repo(), &["b".into()]))
        .unwrap();

    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: vec!["a".to_owned(), "b".to_owned()],
            unstaged: vec![],
        }
    );
}

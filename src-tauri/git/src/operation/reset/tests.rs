use super::*;
use crate::git_process::on_path;
use crate::test_repo::ChangedPaths;
use crate::test_repo::histories::{TwoCommits, two_commits, with_a_staged_and_an_unstaged_edit};

#[test]
fn a_soft_reset_moves_head_and_keeps_the_later_commit_and_the_staged_edit_staged() {
    let (repository, first) = with_a_staged_and_an_unstaged_edit();

    reset(&repository.repo(), first, ResetMode::Soft, on_path).unwrap();

    assert_eq!(repository.id_of("HEAD"), first);
    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: vec!["later.txt".to_owned(), "staged.txt".to_owned()],
            unstaged: vec!["unstaged.txt".to_owned()],
        }
    );
    repository.assert_file_content("staged.txt", "staged edit");
    repository.assert_file_content("unstaged.txt", "unstaged edit");
}

#[test]
fn a_mixed_reset_moves_head_and_keeps_every_edit_in_the_working_tree_alone() {
    let (repository, first) = with_a_staged_and_an_unstaged_edit();

    reset(&repository.repo(), first, ResetMode::Mixed, on_path).unwrap();

    assert_eq!(repository.id_of("HEAD"), first);
    assert_eq!(
        repository.changed_paths(),
        ChangedPaths {
            staged: vec![],
            unstaged: vec![
                "later.txt".to_owned(),
                "staged.txt".to_owned(),
                "unstaged.txt".to_owned(),
            ],
        }
    );
    repository.assert_file_content("staged.txt", "staged edit");
    repository.assert_file_content("unstaged.txt", "unstaged edit");
}

#[test]
fn a_hard_reset_moves_head_and_leaves_the_files_as_that_commit_has_them() {
    let (repository, first) = with_a_staged_and_an_unstaged_edit();

    reset(&repository.repo(), first, ResetMode::Hard, on_path).unwrap();

    assert_eq!(repository.id_of("HEAD"), first);
    assert_eq!(repository.changed_paths(), ChangedPaths::default());
    repository.assert_file_content("staged.txt", "base");
    repository.assert_file_content("unstaged.txt", "base");
}

#[test]
fn a_reset_takes_out_of_the_index_what_another_writer_staged_first() {
    let TwoCommits {
        repository, first, ..
    } = two_commits();

    repository
        .act_while_another_writer_stages("a.txt", || {
            reset(&repository.repo(), first, ResetMode::Mixed, on_path)
        })
        .unwrap();

    assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
}

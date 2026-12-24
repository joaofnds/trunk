use git2::Delta;

use super::{DiffRequestOptions, commit_diff, file_indices, staged_diff};
use crate::test_repo::{commit_files, fixture, stage_link};

fn head_diff(repo: &git2::Repository) -> git2::Diff<'_> {
    let commit = repo.head().unwrap().peel_to_commit().unwrap();

    commit_diff(repo, &commit, &DiffRequestOptions::default()).unwrap()
}

mod file_indices {
    use super::*;

    #[test]
    fn finds_a_file_by_its_path() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n")), ("b.txt", Some("b\n"))]);

        assert_eq!(file_indices(&head_diff(&repo), b"b.txt"), [1]);
    }

    #[test]
    fn finds_a_renamed_file_by_the_path_it_had() {
        let (_dir, repo) = fixture();
        let content = Some("one\ntwo\nthree\n");
        commit_files(&repo, &[("old.txt", content)]);
        commit_files(&repo, &[("old.txt", None), ("new.txt", content)]);

        assert_eq!(file_indices(&head_diff(&repo), b"old.txt"), [0]);
    }

    #[test]
    fn finds_the_removed_file_before_the_link_that_replaced_it() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n")), ("b.txt", Some("b\n"))]);
        stage_link(&repo, "b.txt", "a.txt");
        let diff = staged_diff(&repo, &DiffRequestOptions::default()).unwrap();

        let found: Vec<_> = file_indices(&diff, b"b.txt")
            .into_iter()
            .map(|index| diff.get_delta(index).unwrap().status())
            .collect();

        assert_eq!(found, [Delta::Deleted, Delta::Added]);
    }

    #[test]
    fn finds_nothing_for_a_file_the_diff_left_alone() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n"))]);

        assert_eq!(
            file_indices(&head_diff(&repo), b"b.txt"),
            Vec::<usize>::new()
        );
    }
}

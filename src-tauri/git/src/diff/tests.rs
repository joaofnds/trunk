use super::{DiffRequestOptions, commit_diff, file_index};
use crate::test_repo::{commit_files, fixture};

fn head_diff(repo: &git2::Repository) -> git2::Diff<'_> {
    let commit = repo.head().unwrap().peel_to_commit().unwrap();

    commit_diff(repo, &commit, &DiffRequestOptions::default()).unwrap()
}

mod file_index {
    use super::*;

    #[test]
    fn finds_a_file_by_its_path() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n")), ("b.txt", Some("b\n"))]);

        assert_eq!(file_index(&head_diff(&repo), b"b.txt"), Some(1));
    }

    #[test]
    fn finds_a_renamed_file_by_the_path_it_had() {
        let (_dir, repo) = fixture();
        let content = Some("one\ntwo\nthree\n");
        commit_files(&repo, &[("old.txt", content)]);
        commit_files(&repo, &[("old.txt", None), ("new.txt", content)]);

        assert_eq!(file_index(&head_diff(&repo), b"old.txt"), Some(0));
    }

    #[test]
    fn finds_nothing_for_a_file_the_diff_left_alone() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n"))]);

        assert_eq!(file_index(&head_diff(&repo), b"b.txt"), None);
    }
}

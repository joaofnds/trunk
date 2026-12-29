mod head_diffs;

use git2::Delta;

use super::{DiffRequestOptions, commit_diff, file_indices, staged_diff};
use crate::test_repo::{commit_files, fixture, stage_link};
use head_diffs::head_diff;

#[test]
fn the_full_file_shows_every_line_however_far_from_a_change() {
    const LINES: usize = 100_010;
    let (_dir, repo) = fixture();
    let unchanged = "same\n".repeat(LINES);
    commit_files(&repo, &[("long.txt", Some(&unchanged))]);
    commit_files(&repo, &[("long.txt", Some(&format!("first\n{unchanged}")))]);
    let commit = repo.head().unwrap().peel_to_commit().unwrap();
    let full_file = DiffRequestOptions {
        show_full_file: true,
        ..DiffRequestOptions::default()
    };

    let diff = commit_diff(&repo, &commit, &full_file).unwrap();

    let patch = git2::Patch::from_diff(&diff, 0).unwrap().unwrap();
    assert_eq!(patch.num_lines_in_hunk(0).unwrap(), LINES + 1);
}

mod file_indices {
    use super::*;

    #[test]
    fn finds_a_file_by_its_path() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n")), ("b.txt", Some("b\n"))]);

        assert_eq!(file_indices(&head_diff(&repo), &"b.txt".into()), [1]);
    }

    #[test]
    fn finds_a_renamed_file_by_the_path_it_had() {
        let (_dir, repo) = fixture();
        let content = Some("one\ntwo\nthree\n");
        commit_files(&repo, &[("old.txt", content)]);
        commit_files(&repo, &[("old.txt", None), ("new.txt", content)]);

        assert_eq!(file_indices(&head_diff(&repo), &"old.txt".into()), [0]);
    }

    #[test]
    fn finds_the_removed_file_before_the_link_that_replaced_it() {
        let (_dir, repo) = fixture();
        commit_files(&repo, &[("a.txt", Some("a\n")), ("b.txt", Some("b\n"))]);
        stage_link(&repo, "b.txt", "a.txt");
        let diff = staged_diff(&repo, &DiffRequestOptions::default()).unwrap();

        let found: Vec<_> = file_indices(&diff, &"b.txt".into())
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
            file_indices(&head_diff(&repo), &"b.txt".into()),
            Vec::<usize>::new()
        );
    }
}

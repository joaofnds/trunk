mod head_file_stats;

use super::FileStat;
use crate::test_repo::{commit_files, fixture};
use head_file_stats::of_head;

#[test]
fn a_commit_counts_the_lines_of_each_file_apart() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("alpha\nbeta\n")), ("b", Some("one\n"))]);
    commit_files(
        &repo,
        &[
            ("a", Some("alpha\nBETA\ngamma\n")),
            ("b", None),
            ("c", Some("new\n")),
        ],
    );

    assert_eq!(
        of_head(&repo),
        [
            FileStat {
                path: "a".into(),
                insertions: 2,
                deletions: 1,
            },
            FileStat {
                path: "b".into(),
                insertions: 0,
                deletions: 1,
            },
            FileStat {
                path: "c".into(),
                insertions: 1,
                deletions: 0,
            },
        ]
    );
}

#[test]
fn a_renamed_file_counts_its_edit_under_its_new_name() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("old", Some("1\n2\n3\n4\n5\n"))]);
    commit_files(&repo, &[("old", None), ("new", Some("1\n2\n3\n4\nfive\n"))]);

    assert_eq!(
        of_head(&repo),
        [FileStat {
            path: "new".into(),
            insertions: 1,
            deletions: 1,
        }]
    );
}

#[test]
fn a_binary_file_has_no_lines_to_count() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("binary", Some("\0\n\u{1}\n"))]);

    assert_eq!(
        of_head(&repo),
        [FileStat {
            path: "binary".into(),
            insertions: 0,
            deletions: 0,
        }]
    );
}

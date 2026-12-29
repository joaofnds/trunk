mod tracked;

use std::fs;

use super::*;
use crate::git_path::display_git_path;
use crate::test_repo::lookalikes::{self, NOT_UTF8, READS_THE_SAME};
use tracked::{paths, repo_tracking};

#[test]
fn lists_tracked_files_excluding_untracked() {
    let (dir, repo) = repo_tracking(&[("tracked.txt", "one\n")]);
    fs::write(dir.path().join("untracked.txt"), "two\n").unwrap();

    let files = tracked_files(&repo).unwrap();

    assert_eq!(paths(&files), vec!["tracked.txt"]);
}

#[test]
fn marks_changed_files() {
    let (dir, repo) = repo_tracking(&[("edited.txt", "one\n"), ("untouched.txt", "two\n")]);
    fs::write(dir.path().join("edited.txt"), "edited\n").unwrap();

    let files = tracked_files(&repo).unwrap();

    assert_eq!(
        files,
        vec![
            TrackedFile {
                path: "edited.txt".into(),
                changed: true,
            },
            TrackedFile {
                path: "untouched.txt".into(),
                changed: false,
            },
        ]
    );
}

#[test]
fn an_ignored_file_is_absent() {
    let (dir, repo) = repo_tracking(&[(".gitignore", "secret.txt\n")]);
    fs::write(dir.path().join("secret.txt"), "hidden\n").unwrap();

    let files = tracked_files(&repo).unwrap();

    assert_eq!(paths(&files), vec![".gitignore"]);
}

#[test]
fn lists_paths_in_sorted_order() {
    let (_dir, repo) = repo_tracking(&[
        ("src/z.rs", "z\n"),
        ("README.md", "r\n"),
        ("src/a.rs", "a\n"),
    ]);

    let files = tracked_files(&repo).unwrap();

    assert_eq!(paths(&files), vec!["README.md", "src/a.rs", "src/z.rs"]);
}

#[test]
fn lists_a_name_that_is_not_utf8_beside_the_file_whose_name_reads_the_same() {
    let repository = lookalikes::both_staged();

    let files = tracked_files(&repository.repo()).unwrap();

    let shown: Vec<_> = files.iter().map(|file| file.path.clone()).collect();
    assert_eq!(
        shown,
        [
            "anchor".into(),
            READS_THE_SAME.into(),
            display_git_path(NOT_UTF8)
        ]
    );
}

#[test]
fn a_staged_change_marks_the_file_changed() {
    let (dir, repo) = repo_tracking(&[("staged.txt", "one\n")]);
    fs::write(dir.path().join("staged.txt"), "two\n").unwrap();
    let mut index = repo.index().unwrap();
    index.add_path(std::path::Path::new("staged.txt")).unwrap();
    index.write().unwrap();
    drop(index);

    let files = tracked_files(&repo).unwrap();

    assert!(files[0].changed);
}

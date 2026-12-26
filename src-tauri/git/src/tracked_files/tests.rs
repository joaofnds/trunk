use std::fs;

use git2::Repository;
use tempfile::TempDir;

use super::*;
use crate::test_repo::RepositoryBuilder;

fn repo_tracking(files: &[(&str, &str)]) -> (TempDir, Repository) {
    let mut builder = RepositoryBuilder::new();
    for (path, content) in files {
        builder.with_file(path, content);
    }
    let dir: TempDir = builder.with_commit("initial").build();
    let repo = Repository::open(dir.path()).unwrap();

    (dir, repo)
}

fn paths(files: &[TrackedFile]) -> Vec<&str> {
    files.iter().map(|f| f.path.as_str()).collect()
}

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
                path: "edited.txt".to_string(),
                changed: true,
            },
            TrackedFile {
                path: "untouched.txt".to_string(),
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

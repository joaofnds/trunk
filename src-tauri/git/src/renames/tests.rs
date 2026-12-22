use std::fmt::Write as _;

use git2::{Delta, FileMode, Index, IndexEntry, IndexTime, Oid, Repository, Tree};

use super::{Sides, paired_diff};
use crate::diff::DiffRequestOptions;
use crate::test_repo::fixture;

/// Past the number of files Trunk pairs by comparing every one with every other.
const MANY: usize = 120;

#[derive(Clone)]
struct File {
    path: String,
    contents: String,
    mode: FileMode,
}

fn file(path: impl Into<String>, contents: impl Into<String>) -> File {
    File {
        path: path.into(),
        contents: contents.into(),
        mode: FileMode::Blob,
    }
}

fn link(path: &str, target: &str) -> File {
    File {
        mode: FileMode::Link,
        ..file(path, target)
    }
}

/// Twenty lines no other `seed` shares.
fn text(seed: &str) -> String {
    (1..=20).fold(String::new(), |mut text, line| {
        writeln!(text, "{seed} {line}").unwrap();
        text
    })
}

/// `count` files in `dir`, whose contents follow from their place.
fn directory(dir: &str, count: usize) -> Vec<File> {
    (0..count)
        .map(|place| file(format!("{dir}/f{place:03}"), text(&place.to_string())))
        .collect()
}

fn edited(files: Vec<File>) -> Vec<File> {
    files
        .into_iter()
        .map(|file| File {
            contents: format!("{}edited\n", file.contents),
            ..file
        })
        .collect()
}

fn index_of(repo: &Repository, files: &[File]) -> Index {
    let mut index = Index::new().unwrap();
    for file in files {
        index
            .add(&IndexEntry {
                ctime: IndexTime::new(0, 0),
                mtime: IndexTime::new(0, 0),
                dev: 0,
                ino: 0,
                mode: file.mode.into(),
                uid: 0,
                gid: 0,
                file_size: 0,
                id: repo.blob(file.contents.as_bytes()).unwrap(),
                flags: 0,
                flags_extended: 0,
                path: file.path.clone().into_bytes(),
            })
            .unwrap();
    }
    index
}

fn tree_of<'r>(repo: &'r Repository, files: &[File]) -> Tree<'r> {
    let id: Oid = index_of(repo, files).write_tree_to(repo).unwrap();
    repo.find_tree(id).unwrap()
}

/// What became of each file from `old` to `new`, by the paths it had and has.
fn changes(repo: &Repository, old: &[File], new: &[File]) -> Vec<(Delta, String, String)> {
    let (old, new) = (tree_of(repo, old), tree_of(repo, new));
    let sides = Sides::Trees {
        old: Some(&old),
        new: Some(&new),
    };

    listed(&paired_diff(repo, sides, &DiffRequestOptions::default()).unwrap())
}

fn listed(diff: &git2::Diff<'_>) -> Vec<(Delta, String, String)> {
    let path = |file: git2::DiffFile<'_>| file.path().unwrap().to_str().unwrap().to_owned();
    let mut changes: Vec<_> = diff
        .deltas()
        .map(|delta| {
            (
                delta.status(),
                path(delta.old_file()),
                path(delta.new_file()),
            )
        })
        .collect();
    changes.sort_by(|a, b| a.2.cmp(&b.2));
    changes
}

fn renamed(old: impl Into<String>, new: impl Into<String>) -> (Delta, String, String) {
    (Delta::Renamed, old.into(), new.into())
}

fn changed(delta: Delta, path: &str) -> (Delta, String, String) {
    (delta, path.to_owned(), path.to_owned())
}

/// Each of `count` files of `from`, renamed to its place in `to`.
fn all_renamed(from: &str, to: &str, count: usize) -> Vec<(Delta, String, String)> {
    (0..count)
        .map(|place| renamed(format!("{from}/f{place:03}"), format!("{to}/f{place:03}")))
        .collect()
}

#[test]
fn pairs_a_moved_file_with_the_path_it_had() {
    let (_dir, repo) = fixture();

    let changes = changes(&repo, &[file("old", text("a"))], &[file("new", text("a"))]);

    assert_eq!(changes, [renamed("old", "new")]);
}

mod when_a_directory_of_many_files_moves {
    use super::*;

    #[test]
    fn pairs_every_file() {
        let (_dir, repo) = fixture();

        let changes = changes(&repo, &directory("old", MANY), &directory("new", MANY));

        assert_eq!(changes, all_renamed("old", "new", MANY));
    }

    #[test]
    fn pairs_every_file_past_gits_limit_on_comparisons() {
        let (_dir, repo) = fixture();
        repo.config()
            .unwrap()
            .set_i32("diff.renameLimit", 10)
            .unwrap();

        let changes = changes(
            &repo,
            &directory("old", MANY),
            &edited(directory("new", MANY)),
        );

        assert_eq!(changes, all_renamed("old", "new", MANY));
    }

    #[test]
    fn leaves_a_deleted_file_like_a_moved_one_deleted() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.push(file("like", format!("{}and its own end\n", text("0"))));

        let changes = changes(&repo, &old, &directory("new", MANY));

        let mut expected = vec![changed(Delta::Deleted, "like")];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn pairs_a_file_that_was_renamed_and_edited_too() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.push(file("before", text("own")));
        let mut new = directory("new", MANY);
        new.push(file("after", format!("{}edited\n", text("own"))));

        let changes = changes(&repo, &old, &new);

        let mut expected = vec![renamed("before", "after")];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn keeps_the_files_edited_added_and_deleted_beside_it() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.extend([file("edited", "1\n"), file("gone", text("gone"))]);
        let mut new = directory("new", MANY);
        new.extend([file("edited", "2\n"), file("fresh", text("fresh"))]);

        let changes = changes(&repo, &old, &new);

        let mut expected = vec![
            changed(Delta::Modified, "edited"),
            changed(Delta::Added, "fresh"),
            changed(Delta::Deleted, "gone"),
        ];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn pairs_a_file_whose_old_path_became_a_link() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.push(file("a", text("own")));
        let mut new = directory("new", MANY);
        new.extend([link("a", "b"), file("b", text("own"))]);

        let changes = changes(&repo, &old, &new);

        let mut expected = vec![changed(Delta::Added, "a"), renamed("a", "b")];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn pairs_a_file_moved_into_a_directory_named_as_a_deleted_file() {
        let (_dir, repo) = fixture();
        let mut old = directory("old", MANY);
        old.extend([file("a", text("gone")), file("b", text("own"))]);
        let mut new = directory("new", MANY);
        new.push(file("a/b", text("own")));

        let changes = changes(&repo, &old, &new);

        let mut expected = vec![changed(Delta::Deleted, "a"), renamed("b", "a/b")];
        expected.extend(all_renamed("old", "new", MANY));
        assert_eq!(changes, expected);
    }

    #[test]
    fn counts_only_the_lines_edited() {
        let (_dir, repo) = fixture();
        let (old, new) = (
            tree_of(&repo, &directory("old", MANY)),
            tree_of(&repo, &edited(directory("new", MANY))),
        );
        let sides = Sides::Trees {
            old: Some(&old),
            new: Some(&new),
        };

        let stats = paired_diff(&repo, sides, &DiffRequestOptions::default())
            .unwrap()
            .stats()
            .unwrap();

        assert_eq!((stats.insertions(), stats.deletions()), (MANY, 0));
    }

    #[test]
    fn pairs_every_file_the_index_moved() {
        let (_dir, repo) = fixture();
        let head = tree_of(&repo, &directory("old", MANY));
        let index = index_of(&repo, &directory("new", MANY));
        let sides = Sides::Index {
            head: Some(&head),
            index: &index,
        };

        let diff = paired_diff(&repo, sides, &DiffRequestOptions::default()).unwrap();

        assert_eq!(listed(&diff), all_renamed("old", "new", MANY));
    }
}

#[test]
fn compares_no_unlike_named_files_past_gits_limit_on_comparisons() {
    let (_dir, repo) = fixture();
    repo.config()
        .unwrap()
        .set_i32("diff.renameLimit", 10)
        .unwrap();
    let mut old = directory("old", MANY);
    for file in &mut old {
        file.path.push_str(".before");
    }
    let mut new = edited(directory("new", MANY));
    for file in &mut new {
        file.path.push_str(".after");
    }

    let changes = changes(&repo, &old, &new);

    assert!(changes.iter().all(|(delta, ..)| *delta != Delta::Renamed));
}

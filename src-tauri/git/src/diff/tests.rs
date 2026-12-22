use std::path::Path;

use git2::{Oid, Repository, Signature};
use tempfile::TempDir;

use super::{DiffRequestOptions, Hunk, Line, Origin, file_index, hunks_of};

fn fixture() -> (TempDir, Repository) {
    let dir = TempDir::new().unwrap();
    let repo = Repository::init(dir.path()).unwrap();

    (dir, repo)
}

fn commit(repo: &Repository, files: &[(&str, &[u8])]) -> Oid {
    let mut index = repo.index().unwrap();
    index.clear().unwrap();
    for (name, contents) in files {
        std::fs::write(repo.workdir().unwrap().join(name), contents).unwrap();
        index.add_path(Path::new(name)).unwrap();
    }
    index.write().unwrap();
    let tree = repo.find_tree(index.write_tree().unwrap()).unwrap();
    let signature =
        Signature::new("Fixture", "fixture@example.invalid", &git2::Time::new(0, 0)).unwrap();
    let parent = repo.head().ok().and_then(|head| head.peel_to_commit().ok());
    let parents: Vec<&git2::Commit<'_>> = parent.iter().collect();

    repo.commit(
        Some("HEAD"),
        &signature,
        &signature,
        "change",
        &tree,
        &parents,
    )
    .unwrap()
}

/// The hunks of the one file the commit at HEAD changed.
fn hunks_of_head(repo: &Repository) -> Vec<Hunk> {
    let commit = repo.head().unwrap().peel_to_commit().unwrap();
    let diff = super::commit_diff(repo, &commit, &DiffRequestOptions::default()).unwrap();
    let patch = git2::Patch::from_diff(&diff, 0).unwrap().unwrap();

    hunks_of(&patch).unwrap()
}

fn head_diff(repo: &Repository) -> git2::Diff<'_> {
    let commit = repo.head().unwrap().peel_to_commit().unwrap();

    super::commit_diff(repo, &commit, &DiffRequestOptions::default()).unwrap()
}

#[test]
fn a_line_keeps_the_bytes_git_holds_for_it() {
    let (_dir, repo) = fixture();
    commit(&repo, &[("a.txt", b"caf\xe9\n")]);

    let hunks = hunks_of_head(&repo);

    assert_eq!(hunks[0].lines[0].content, b"caf\xe9\n");
}

#[test]
fn each_line_carries_its_origin_and_the_lines_it_is_on() {
    let (_dir, repo) = fixture();
    commit(&repo, &[("a.txt", b"kept\ngone\n")]);
    commit(&repo, &[("a.txt", b"kept\ncome\n")]);

    let hunks = hunks_of_head(&repo);

    assert_eq!(
        hunks[0].lines,
        [
            Line {
                origin: Origin::Context,
                content: b"kept\n".to_vec(),
                old_lineno: Some(1),
                new_lineno: Some(1)
            },
            Line {
                origin: Origin::Delete,
                content: b"gone\n".to_vec(),
                old_lineno: Some(2),
                new_lineno: None
            },
            Line {
                origin: Origin::Add,
                content: b"come\n".to_vec(),
                old_lineno: None,
                new_lineno: Some(2)
            },
        ]
    );
}

#[test]
fn a_note_that_a_side_ends_without_a_newline_is_on_no_line() {
    let (_dir, repo) = fixture();
    commit(&repo, &[("a.txt", b"open")]);

    let hunks = hunks_of_head(&repo);

    assert_eq!(
        hunks[0].lines[1],
        Line {
            origin: Origin::NoNewline,
            content: b"\n\\ No newline at end of file\n".to_vec(),
            old_lineno: None,
            new_lineno: None
        }
    );
}

#[test]
fn a_hunk_carries_its_header_and_the_lines_it_spans() {
    let (_dir, repo) = fixture();
    commit(&repo, &[("a.txt", b"one\ntwo\n")]);
    commit(&repo, &[("a.txt", b"one\n2\nthree\n")]);

    let hunk = &hunks_of_head(&repo)[0];

    assert_eq!(
        (
            hunk.header.as_slice(),
            hunk.old_start,
            hunk.old_lines,
            hunk.new_start,
            hunk.new_lines
        ),
        (b"@@ -1,2 +1,3 @@\n".as_slice(), 1, 2, 1, 3)
    );
}

mod file_index {
    use super::*;

    #[test]
    fn finds_a_file_by_its_path() {
        let (_dir, repo) = fixture();
        commit(&repo, &[("a.txt", b"a\n"), ("b.txt", b"b\n")]);

        assert_eq!(file_index(&head_diff(&repo), b"b.txt"), Some(1));
    }

    #[test]
    fn finds_a_renamed_file_by_the_path_it_had() {
        let (_dir, repo) = fixture();
        commit(&repo, &[("old.txt", b"one\ntwo\nthree\n")]);
        commit(&repo, &[("new.txt", b"one\ntwo\nthree\n")]);

        assert_eq!(file_index(&head_diff(&repo), b"old.txt"), Some(0));
    }

    #[test]
    fn finds_nothing_for_a_file_the_diff_left_alone() {
        let (_dir, repo) = fixture();
        commit(&repo, &[("a.txt", b"a\n")]);

        assert_eq!(file_index(&head_diff(&repo), b"b.txt"), None);
    }
}

mod head_tree {
    use super::*;
    use crate::diff::head_tree;

    #[test]
    fn is_the_tree_of_the_commit_head_names() {
        let (_dir, repo) = fixture();
        let oid = commit(&repo, &[("a.txt", b"a\n")]);

        let tree = head_tree(&repo).unwrap();

        assert_eq!(
            tree.map(|tree| tree.id()),
            Some(repo.find_commit(oid).unwrap().tree_id())
        );
    }

    #[test]
    fn is_none_on_a_branch_with_no_commit() {
        let (_dir, repo) = fixture();

        let tree = head_tree(&repo).unwrap();

        assert!(tree.is_none());
    }

    #[test]
    fn fails_when_head_will_not_read() {
        let (dir, repo) = fixture();
        std::fs::write(dir.path().join(".git/HEAD"), "ref: refs/heads/a..b\n").unwrap();

        let tree = head_tree(&repo);

        assert!(tree.is_err());
    }
}

/// A shown hunk rewriting "old" as "new" under one line of context, from `old_start`.
fn rewrite_at(old_start: u32) -> Hunk {
    let line = |origin, content: &[u8]| Line {
        origin,
        content: content.to_vec(),
        old_lineno: None,
        new_lineno: None,
    };

    Hunk {
        old_file: None,
        new_file: None,
        header: format!("@@ -{old_start},2 +{old_start},2 @@\n").into_bytes(),
        old_start,
        old_lines: 2,
        new_start: old_start,
        new_lines: 2,
        lines: vec![
            line(Origin::Context, b"before\n"),
            line(Origin::Delete, b"old\n"),
            line(Origin::Add, b"new\n"),
        ],
    }
}

mod is_shown_as {
    use super::*;

    #[test]
    fn holds_for_the_same_lines_from_the_same_old_line() {
        assert!(rewrite_at(20).is_shown_as(&rewrite_at(20)));
    }

    #[test]
    fn holds_for_a_hunk_whose_new_side_moved() {
        let mut moved = rewrite_at(20);
        moved.new_start = 21;
        moved.header = b"@@ -20,2 +21,2 @@\n".to_vec();

        assert!(moved.is_shown_as(&rewrite_at(20)));
    }

    #[test]
    fn fails_for_the_same_lines_from_another_old_line() {
        assert!(!rewrite_at(21).is_shown_as(&rewrite_at(20)));
    }

    #[test]
    fn fails_for_a_hunk_holding_more_lines_than_shown() {
        let mut fewer = rewrite_at(20);
        fewer.lines.pop();

        assert!(!rewrite_at(20).is_shown_as(&fewer));
    }

    #[test]
    fn fails_for_a_line_whose_origin_changed() {
        let mut flipped = rewrite_at(20);
        flipped.lines[1].origin = Origin::Context;

        assert!(!flipped.is_shown_as(&rewrite_at(20)));
    }

    #[test]
    fn fails_for_a_line_whose_bytes_changed() {
        let mut rewritten = rewrite_at(20);
        rewritten.lines[2].content = b"new\xff\n".to_vec();

        assert!(!rewritten.is_shown_as(&rewrite_at(20)));
    }
}

mod changed_lines {
    use super::*;

    #[test]
    fn names_each_added_and_deleted_line_by_its_place_in_the_hunk() {
        let (_dir, repo) = fixture();
        commit(&repo, &[("a.txt", b"one\ntwo")]);
        commit(&repo, &[("a.txt", b"one\nTWO")]);

        let hunk = &hunks_of_head(&repo)[0];

        assert_eq!(hunk.changed_lines(), [1, 3]);
    }
}

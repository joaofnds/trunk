use super::*;
use crate::file_diff::{DiffOrigin, unstaged_file};
use std::fs;
use tempfile::TempDir;
use trunk_git::diff::DiffRequestOptions;

/// A repo whose committed `f.txt` holds `before`, with `after` in the
/// working tree, so the diff is the one the staging view renders.
fn workdir_hunks(before: &str, after: &str) -> Vec<DiffHunk> {
    let dir = TempDir::new().unwrap();
    let repo = git2::Repository::init(dir.path()).unwrap();
    let file = dir.path().join("f.txt");
    fs::write(&file, before).unwrap();
    {
        let mut index = repo.index().unwrap();
        index.add_path(std::path::Path::new("f.txt")).unwrap();
        index.write().unwrap();
    }
    fs::write(&file, after).unwrap();

    unstaged_file(&repo, "f.txt", &DiffRequestOptions::default())
        .unwrap()
        .unwrap()
        .hunks
}

fn origins(hunks: &[DiffHunk]) -> Vec<&DiffOrigin> {
    hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .map(|l| &l.origin)
        .collect()
}

#[test]
fn the_no_newline_marker_reads_as_its_own_origin_not_as_context() {
    let hunks = workdir_hunks("a\nlast", "a\nlast\n");

    assert_eq!(
        origins(&hunks),
        vec![
            &DiffOrigin::Context,
            &DiffOrigin::Delete,
            &DiffOrigin::NoNewline,
            &DiffOrigin::Add,
        ],
        "the marker git prints between the two halves is not a line of either side"
    );
}

#[test]
fn a_marker_keeps_its_seat_so_staging_line_indices_stay_true() {
    let hunks = workdir_hunks("a\nlast", "a\nlast\n");

    assert_eq!(
        hunks[0].lines.len(),
        4,
        "staging addresses lines by index into this vector, so dropping the \
         marker would stage the wrong lines"
    );
}

#[test]
fn a_marker_renders_as_one_line_of_text() {
    let hunks = workdir_hunks("a\nlast", "a\nlast\n");

    assert_eq!(
        hunks[0].lines[2].content, "\\ No newline at end of file\n",
        "libgit2 prefixes the newline that closes the annotated line; kept, it \
         paints a blank row above the marker"
    );
}

#[test]
fn a_marker_carries_no_line_numbers() {
    let hunks = workdir_hunks("a\nlast", "a\nlast\n");
    let marker = &hunks[0].lines[2];

    assert_eq!((marker.old_lineno, marker.new_lineno), (None, None));
}

#[test]
fn the_replacement_around_a_marker_pairs_across_it() {
    let hunks = workdir_hunks(
        "a\nthe quick brown fox jumps over the lazy dog",
        "a\nthe quick brown cat jumps over the lazy dog\n",
    );
    let lines = &hunks[0].lines;

    assert_eq!(
        (&lines[1].pairing, &lines[3].pairing),
        (
            &LinePairing::Partner { line: 3 },
            &LinePairing::Partner { line: 1 }
        ),
        "the delete and the add are one replacement, so the split view seats them in one row"
    );
}

#[test]
fn the_word_diff_reaches_across_a_marker_to_emphasize_the_changed_word() {
    let hunks = workdir_hunks(
        "a\nthe quick brown fox jumps over the lazy dog",
        "a\nthe quick brown cat jumps over the lazy dog\n",
    );
    let lines = &hunks[0].lines;

    assert!(
        lines[1].spans.iter().any(|s| s.emphasized) && lines[3].spans.iter().any(|s| s.emphasized),
        "the marker sitting between the two halves must not block word-level emphasis"
    );
}

#[test]
fn a_marker_after_a_context_line_reads_as_a_marker_too() {
    let hunks = workdir_hunks("x\ny\nlast", "CHANGED\ny\nlast");

    assert_eq!(
        origins(&hunks).last(),
        Some(&&DiffOrigin::NoNewline),
        "a file that lacks its final newline on both sides still ends with the marker"
    );
}

/// The status of the one file that differs between two trees holding "f" under each mode.
fn status_between_modes(before: i32, after: i32) -> DiffStatus {
    let (_directory, repo) = trunk_git::test_repo::fixture();
    let content = repo.blob(b"target").unwrap();
    let tree = |mode| {
        let mut builder = repo.treebuilder(None).unwrap();
        builder.insert("f", content, mode).unwrap();
        repo.find_tree(builder.write().unwrap()).unwrap()
    };
    let diff = repo
        .diff_tree_to_tree(
            Some(&tree(before)),
            Some(&tree(after)),
            Some(git2::DiffOptions::new().include_typechange(true)),
        )
        .unwrap();

    file_metadata_list(&diff)[0].status
}

#[test]
fn a_file_turned_into_a_symlink_is_a_typechange() {
    assert_eq!(
        status_between_modes(0o100_644, 0o120_000),
        DiffStatus::Typechange
    );
}

#[test]
fn a_file_in_conflict_is_conflicted() {
    let (_directory, repo) = trunk_git::test_repo::fixture();
    trunk_git::test_repo::conflict(&repo, "f", ["base\n", "ours\n", "theirs\n"]);

    let file = unstaged_file(&repo, "f", &DiffRequestOptions::default())
        .unwrap()
        .unwrap();

    assert_eq!(file.status, DiffStatus::Conflicted);
}

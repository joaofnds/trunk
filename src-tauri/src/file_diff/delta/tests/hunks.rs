use std::fs;

use trunk_git::diff::{DiffRequestOptions, Origin};
use trunk_git::test_repo::fixture_with_a_staged_file;

use crate::file_diff::{DiffHunk, unstaged_file};

pub(super) fn workdir_hunks(before: &str, after: &str) -> Vec<DiffHunk> {
    let (dir, repo) = fixture_with_a_staged_file("f.txt", before);
    fs::write(dir.path().join("f.txt"), after).unwrap();

    unstaged_file(&repo, &"f.txt".into(), &DiffRequestOptions::default())
        .unwrap()
        .unwrap()
        .hunks
}

pub(super) fn origins(hunks: &[DiffHunk]) -> Vec<&Origin> {
    hunks
        .iter()
        .flat_map(|h| h.lines.iter())
        .map(|l| &l.origin)
        .collect()
}

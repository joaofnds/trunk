//! A link's text is the place it points to, which half a change would break.

use std::fs;
use std::path::Path;

use git2::Repository;
use tempfile::TempDir;

use super::actions::{discard_hunk, discard_these_lines, stage_hunk, stage_these_lines};
use super::hunks::unstaged_hunk;
use super::on_disk::staged_text;
use crate::error::Code;
use crate::test_repo::{commit_files, fixture, replace_with_a_link, stage_link};

fn pointed_elsewhere() -> (TempDir, Repository) {
    let (dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("1\n"))]);
    stage_link(&repo, "a", "one");
    commit_files(&repo, &[]);
    replace_with_a_link(&repo, "a", "two");

    (dir, repo)
}

#[test]
fn refuses_to_stage_one_of_its_lines() {
    let (_dir, repo) = pointed_elsewhere();
    let shown = unstaged_hunk(&repo, "a", 0);

    let refused = stage_these_lines(&repo, "a", &shown, &["+two"]);

    assert_eq!(refused, Err(Code::OnlyWhole));
    assert_eq!(staged_text(&repo, "a"), "one");
}

#[test]
fn refuses_to_discard_one_of_its_lines() {
    let (dir, repo) = pointed_elsewhere();
    let shown = unstaged_hunk(&repo, "a", 0);

    let refused = discard_these_lines(&repo, "a", &shown, &["-one"]);

    assert_eq!(refused, Err(Code::OnlyWhole));
    assert_eq!(
        fs::read_link(dir.path().join("a")).unwrap(),
        Path::new("two")
    );
}

#[test]
fn stages_its_whole_change() {
    let (_dir, repo) = pointed_elsewhere();
    let shown = unstaged_hunk(&repo, "a", 0);

    stage_hunk(&repo, "a", &shown).unwrap();

    assert_eq!(staged_text(&repo, "a"), "two");
}

#[test]
fn discards_its_whole_change() {
    let (dir, repo) = pointed_elsewhere();
    let shown = unstaged_hunk(&repo, "a", 0);

    discard_hunk(&repo, "a", &shown).unwrap();

    assert_eq!(
        fs::read_link(dir.path().join("a")).unwrap(),
        Path::new("one")
    );
}

//! A file replaced by a link holds one side's lines as text and the other's as the
//! place it points to, so no single line can go from one to the other.

mod typechanges;

use std::fs;
use std::path::Path;

use super::actions::{discard_hunk, stage_hunk, unstage_hunk};
use super::hunks::{staged_hunk, unstaged_hunk};
use super::on_disk::staged_mode;
use crate::error::Code;
use crate::test_repo::{commit_files, fixture, stage_link};
use typechanges::replaced_by_a_link;

const LINK: &str = "120000";

#[test]
fn refuses_to_stage_its_lines() {
    let (_dir, repo) = replaced_by_a_link();
    let shown = unstaged_hunk(&repo, "a", 0);

    let refused = stage_hunk(&repo, "a", &shown);

    assert_eq!(refused, Err(Code::OnlyWhole));
    assert_eq!(staged_mode(&repo, "a"), "100644");
}

#[test]
fn refuses_to_unstage_its_lines() {
    let (_dir, repo) = fixture();
    commit_files(&repo, &[("a", Some("one\ntwo\n"))]);
    stage_link(&repo, "a", "elsewhere");
    let shown = staged_hunk(&repo, "a", 0);

    let refused = unstage_hunk(&repo, "a", &shown);

    assert_eq!(refused, Err(Code::OnlyWhole));
    assert_eq!(staged_mode(&repo, "a"), LINK);
}

#[test]
fn refuses_to_discard_its_lines() {
    let (dir, repo) = replaced_by_a_link();
    let shown = unstaged_hunk(&repo, "a", 0);

    let refused = discard_hunk(&repo, "a", &shown);

    assert_eq!(refused, Err(Code::OnlyWhole));
    assert_eq!(
        fs::read_link(dir.path().join("a")).unwrap(),
        Path::new("elsewhere")
    );
}

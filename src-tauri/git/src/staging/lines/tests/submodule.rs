//! A submodule's change reads as two lines of text, and libgit2 ends the process when it
//! applies a patch of them.

mod submodules;

use std::path::Path;

use super::actions::{discard_hunk, stage_hunk, unstage_hunk};
use super::hunks::{staged_hunk, unstaged_hunk};
use crate::error::Code;
use crate::test_repo::commit_files;
use submodules::{stage_submodule_at, with_a_commit_in_a_submodule};

#[test]
fn refuses_to_stage_its_lines() {
    let (_dir, repo, first) = with_a_commit_in_a_submodule();
    stage_submodule_at(&repo, first);
    let shown = unstaged_hunk(&repo, "inner", 0);

    let refused = stage_hunk(&repo, "inner", &shown);

    assert_eq!(refused, Err(Code::OnlyWhole));
}

#[test]
fn refuses_to_unstage_its_lines() {
    let (_dir, repo, first) = with_a_commit_in_a_submodule();
    stage_submodule_at(&repo, first);
    let shown = staged_hunk(&repo, "inner", 0);

    let refused = unstage_hunk(&repo, "inner", &shown);

    assert_eq!(refused, Err(Code::OnlyWhole));
}

#[test]
fn refuses_to_unstage_the_lines_of_its_removal() {
    let (_dir, repo, first) = with_a_commit_in_a_submodule();
    stage_submodule_at(&repo, first);
    commit_files(&repo, &[]);
    let mut index = repo.index().unwrap();
    index.remove_path(Path::new("inner")).unwrap();
    index.write().unwrap();
    let shown = staged_hunk(&repo, "inner", 0);

    let refused = unstage_hunk(&repo, "inner", &shown);

    assert_eq!(refused, Err(Code::OnlyWhole));
}

#[test]
fn refuses_to_discard_its_lines() {
    let (_dir, repo, first) = with_a_commit_in_a_submodule();
    stage_submodule_at(&repo, first);
    let shown = unstaged_hunk(&repo, "inner", 0);

    let refused = discard_hunk(&repo, "inner", &shown);

    assert_eq!(refused, Err(Code::OnlyWhole));
}

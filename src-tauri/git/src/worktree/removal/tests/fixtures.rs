use std::fs;
use std::path::PathBuf;

use crate::error::Code;
use crate::test_repo::HeldBranch;
use crate::worktree::WorktreeRemoval;

#[track_caller]
pub(crate) fn assert_kept_from(held: &HeldBranch, removal: &WorktreeRemoval) {
    let before = held.contents();

    let error = held.session.delete_with("held", removal).unwrap_err();

    assert_eq!(error.code, Code::WorktreeChanged);
    assert_eq!(held.contents(), before);
}

/// Adds the folder `kept` to the worktree with `files` files in it.
pub(crate) fn add_a_folder_of(held: &HeldBranch, files: usize) -> PathBuf {
    let kept = held.worktree.join("kept");
    fs::create_dir(&kept).unwrap();
    for number in 0..files {
        held.write(&format!("kept/{number}.txt"), "kept");
    }

    kept
}

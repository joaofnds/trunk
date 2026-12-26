use std::fs::{self, Permissions};
use std::os::unix::fs::PermissionsExt as _;
use std::path::Path;

use git2::Repository;

use crate::error::Code;
use crate::test_repo::{HeldBranch, commit_files, git, stage_path};
use crate::worktree::RemovalRisk;

pub(crate) fn with_an_edited_file() -> HeldBranch {
    let held = HeldBranch::new();
    held.write("file.txt", "edited");

    held
}

pub(crate) fn with_a_deleted_file() -> HeldBranch {
    let held = HeldBranch::new();
    fs::remove_file(held.worktree.join("file.txt")).unwrap();

    held
}

pub(crate) fn with_an_untracked_file() -> HeldBranch {
    let held = HeldBranch::new();
    fs::create_dir(held.worktree.join("notes")).unwrap();
    held.write("notes/todo.txt", "new");

    held
}

pub(crate) fn with_an_index_that_will_not_read() -> HeldBranch {
    let held = HeldBranch::new();
    fs::write(held.record("index"), "not an index").unwrap();

    held
}

pub(crate) fn locked_because(reason: &str) -> HeldBranch {
    let held = HeldBranch::new();
    fs::write(held.record("locked"), reason).unwrap();

    held
}

pub(crate) fn locked_by_a_file_that_will_not_read() -> HeldBranch {
    let held = locked_because("secret");
    fs::set_permissions(held.record("locked"), Permissions::from_mode(0o000)).unwrap();

    held
}

pub(crate) fn with_the_files_of_a_submodule_in_its_records() -> HeldBranch {
    let held = HeldBranch::new();
    fs::create_dir_all(held.record("modules/lib")).unwrap();

    held
}

pub(crate) fn with_a_repository_inside_it() -> HeldBranch {
    let held = HeldBranch::new();
    commit_a_repository_inside(&held.worktree);

    held
}

pub(crate) fn locked_with_submodules_in_both_places() -> HeldBranch {
    let held = with_the_files_of_a_submodule_in_its_records();
    commit_a_repository_inside(&held.worktree);
    fs::write(held.record("locked"), "").unwrap();

    held
}

fn commit_a_repository_inside(worktree: &Path) {
    let inner = Repository::init(worktree.join("inner")).unwrap();
    commit_files(&inner, &[("only-here.txt", Some("precious"))]);
    stage_path(&Repository::open(worktree).unwrap(), "inner");

    git(worktree, &["commit", "--message", "add inner"]);
}

#[track_caller]
pub(crate) fn assert_warns_of<const N: usize>(held: &HeldBranch, reasons: [RemovalRisk; N]) {
    let assessed = held.assess().unwrap();

    assert_eq!(assessed, held.warned_of(reasons.into()));
}

#[track_caller]
pub(crate) fn assert_goes_only_on_the_go_ahead(held: &HeldBranch) {
    let before = held.contents();

    let error = held.accept_the_offer().unwrap_err();
    let after_the_refusal = held.contents();
    held.go_ahead().unwrap();

    assert_eq!(error.code, Code::WorktreeAtRisk);
    assert_eq!(after_the_refusal, before);
    held.assert_gone();
}

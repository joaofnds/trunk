use std::fs;

#[cfg(unix)]
use crate::error::Code;
use crate::stash::save_staged;
#[cfg(unix)]
use crate::stash::tests::fixture::newest;
#[cfg(unix)]
use crate::test_repo::HeldMode;
use crate::test_repo::histories::{one_commit, with_a_file_marked_intent_to_add};
use crate::test_repo::{TestRepository, leave_out, stage, stage_removal};

#[test]
fn puts_a_staged_deletion_back() {
    let repository = one_commit();
    stage_removal(&repository.repo(), "file.txt");

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("file.txt", "hello");
    repository.assert_status_clean();
}

#[test]
fn leaves_a_file_marked_intent_to_add_as_it_was() {
    let repository = with_a_file_marked_intent_to_add("new.txt");
    stage(&repository.repo(), &[("file.txt", "staged edit")]);

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("file.txt", "hello");
    repository.assert_file_content("new.txt", "new");
    assert_eq!(repository.changed_paths().unstaged, ["new.txt"]);
}

#[test]
fn removes_the_folders_a_new_file_leaves_empty() {
    let repository = one_commit();
    fs::create_dir_all(repository.repo_path().join("new/deep")).unwrap();
    stage(&repository.repo(), &[("new/deep/file.txt", "new")]);

    save_staged(&repository.repo(), "wip").unwrap();

    assert!(!fs::exists(repository.repo_path().join("new")).unwrap());
}

#[test]
fn does_not_show_a_file_outside_the_sparse_checkout_as_deleted() {
    let repository = TestRepository::builder()
        .with_file("file.txt", "base")
        .with_file("left-out.txt", "left out")
        .with_commit("base")
        .build();
    leave_out(&repository.repo(), "left-out.txt");
    stage(&repository.repo(), &[("file.txt", "staged")]);

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_status_clean();
}

/// Git removes a file before it writes it anew, which the folder's mode decides alone.
#[cfg(unix)]
#[test]
fn says_the_changes_are_still_staged_when_a_file_will_not_be_put_back() {
    let repository = TestRepository::builder()
        .with_file("locked/file.txt", "committed\n")
        .with_commit("Initial commit")
        .build();
    stage(&repository.repo(), &[("locked/file.txt", "staged\n")]);
    let folder = repository.repo_path().join("locked");
    let locked = HeldMode::new(&folder, 0o500, 0o755);

    let refused = save_staged(&repository.repo(), "wip").unwrap_err();

    drop(locked);
    assert_eq!(refused.code, Code::StashIncomplete);
    assert!(
        refused.message.contains("still staged"),
        "{}",
        refused.message
    );
    repository.assert_stash_content(newest(&repository), "locked/file.txt", "staged\n");
    repository.assert_file_content("locked/file.txt", "staged\n");
    repository.assert_file_staged("locked/file.txt");
}

#[test]
fn leaves_the_folder_of_a_submodule_staged_for_the_first_time() {
    let repository = one_commit();
    repository.stage_submodule("module");

    save_staged(&repository.repo(), "wip").unwrap();

    repository.assert_file_content("module/inner.txt", "first");
    assert_eq!(repository.paths_staged_over_head(), Vec::<String>::new());
}
